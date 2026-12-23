//! SigLIP 2 B/16-224: one image embedding for text search, the aesthetic score and Standard grouping.

use crate::imgproc::{resize, RgbView};
use crate::runtime::{output_f32, SessionPool};
use crate::{MlError, Result};
use fast_image_resize::{FilterType, ResizeAlg};
use ort::session::Session;
use ort::value::TensorRef;
use std::collections::HashMap;
use std::sync::Mutex;

pub(crate) const DIM: usize = 768;
/// Changes when the preparation of the photo or the constants change.
pub(crate) const ALGO_TAG: &str = "sq1";
const SIZE: usize = 224;
const CONTEXT: usize = 64;
/// 64 tokens never cover more than this.
const MAX_CHARS: usize = 400;
const PAD: i64 = 0;
const EOS: i64 = 1;
const UNKNOWN: i64 = 3;

/// Little-endian f32, made by scripts/siglip-constants.py: the mean image embedding (768), the mean
/// embedding of generic prompts (768), the aesthetic weights (768) and their bias.
static CONSTANTS: &[u8; 4 * (3 * DIM + 1)] = include_bytes!("../assets/siglip2_b16.f32");

fn constants(from: usize, n: usize) -> impl Iterator<Item = f32> {
    CONSTANTS[4 * from..4 * (from + n)].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub(crate) fn l2_normalize(v: &mut [f32]) -> bool {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if !n.is_finite() || n <= f32::EPSILON {
        return false;
    }
    v.iter_mut().for_each(|x| *x /= n);
    true
}

/// SigLIP embeddings all share one large component: without it, cosines spread like DINOv2's.
pub(crate) fn grouping(embedding: &[f32]) -> Option<Vec<f32>> {
    let mut v: Vec<f32> = embedding.iter().zip(constants(0, DIM)).map(|(e, m)| e - m).collect();
    l2_normalize(&mut v).then_some(v)
}

/// On the scale of the LAION V1 predictor (median 4.33, MAD 0.39 on event photos).
pub(crate) fn aesthetic(embedding: &[f32]) -> Option<f32> {
    let dot: f32 = embedding.iter().zip(constants(2 * DIM, DIM)).map(|(e, w)| e * w).sum();
    let s = dot + constants(3 * DIM, 1).next()?;
    s.is_finite().then_some(s)
}

/// The whole photo squashed to a square, as the model was trained.
pub(crate) fn preprocess(img: RgbView<'_>) -> Result<Vec<f32>> {
    let small = resize(img, SIZE as u32, SIZE as u32, ResizeAlg::Convolution(FilterType::CatmullRom))?;
    let plane = SIZE * SIZE;
    let mut out = vec![0f32; 3 * plane];
    for (i, px) in small.data.chunks_exact(3).take(plane).enumerate() {
        for c in 0..3 {
            out[c * plane + i] = px[c] as f32 / 127.5 - 1.0;
        }
    }
    Ok(out)
}

pub(crate) const DIMS: &[(&str, i64)] = &[("batch_size", 1), ("num_channels", 3), ("height", 224), ("width", 224)];

pub(crate) struct Vision {
    pub pool: SessionPool,
}

impl Vision {
    pub(crate) fn embed(&self, img: RgbView<'_>) -> Result<Vec<f32>> {
        let input = preprocess(img)?;
        let mut e = self.pool.with(|session| {
            let tensor = TensorRef::from_array_view(([1usize, 3, SIZE, SIZE], &input[..]))
                .map_err(|e| MlError::Runtime(format!("siglip2 input: {e}")))?;
            let outputs =
                session.run(ort::inputs![tensor]).map_err(|e| MlError::Runtime(format!("siglip2 vision: {e}")))?;
            Ok(output_f32(&outputs, "pooler_output", DIM)?[..DIM].to_vec())
        })?;
        if !l2_normalize(&mut e) {
            return Err(MlError::Runtime("siglip2 vision: degenerate embedding".into()));
        }
        Ok(e)
    }
}

pub(crate) struct Text {
    pub session: Mutex<Session>,
    pub tokenizer: Tokenizer,
}

impl Text {
    /// Not of unit length: only the order of the photos and their distances matter.
    pub(crate) fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let ids = self.tokenizer.encode(text);
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let tensor = TensorRef::from_array_view(([1usize, CONTEXT], &ids[..]))
            .map_err(|e| MlError::Runtime(format!("siglip2 text input: {e}")))?;
        let outputs = session.run(ort::inputs![tensor]).map_err(|e| MlError::Runtime(format!("siglip2 text: {e}")))?;
        let mut e = output_f32(&outputs, "pooler_output", DIM)?[..DIM].to_vec();
        if !l2_normalize(&mut e) {
            return Err(MlError::Runtime("siglip2 text: degenerate embedding".into()));
        }
        // Without what every prompt has in common, some photos stop matching every query.
        e.iter_mut().zip(constants(DIM, DIM)).for_each(|(x, m)| *x -= m);
        Ok(e)
    }
}

/// The Gemma tokenizer of SigLIP 2, read from its SentencePiece file (BPE with byte fallback).
pub(crate) struct Tokenizer {
    /// Piece to id; a lower id merges first.
    pieces: HashMap<String, i64>,
    bytes: [i64; 256],
}

impl Tokenizer {
    pub(crate) fn from_sentencepiece(model: &[u8]) -> Result<Tokenizer> {
        const NORMAL: u64 = 1;
        const BYTE: u64 = 6;
        let mut pieces = HashMap::new();
        let mut bytes = [UNKNOWN; 256];
        let mut id = 0i64;
        let broken = || MlError::Runtime("siglip2 tokenizer: broken file".into());
        let mut fields = Fields(model);
        while let Some((field, value)) = fields.next().map_err(|_| broken())? {
            let (1, Value::Bytes(piece)) = (field, value) else { continue };
            let (mut text, mut kind) = ("", NORMAL);
            let mut inner = Fields(piece);
            while let Some((field, value)) = inner.next().map_err(|_| broken())? {
                match (field, value) {
                    (1, Value::Bytes(b)) => text = std::str::from_utf8(b).map_err(|_| broken())?,
                    (3, Value::Int(k)) => kind = k,
                    _ => {}
                }
            }
            if kind == NORMAL {
                pieces.insert(text.to_string(), id);
            } else if kind == BYTE {
                let hex = text.strip_prefix("<0x").and_then(|t| t.strip_suffix('>')).ok_or_else(broken)?;
                bytes[u8::from_str_radix(hex, 16).map_err(|_| broken())? as usize] = id;
            }
            id += 1;
        }
        if pieces.is_empty() {
            return Err(broken());
        }
        Ok(Tokenizer { pieces, bytes })
    }

    pub(crate) fn encode(&self, text: &str) -> Vec<i64> {
        let words = text.to_lowercase().split_whitespace().collect::<Vec<_>>().join("\u{2581}");
        let words: String = words.chars().take(MAX_CHARS).collect();
        // Byte offsets of the pieces: two neighbours merge into the text between their ends.
        let mut cuts: Vec<usize> = words.char_indices().map(|(i, _)| i).chain([words.len()]).collect();
        // shortcut: every merge looks at every pair again; fine for MAX_CHARS characters.
        while let Some((_, at)) = (1..cuts.len().saturating_sub(1))
            .filter_map(|i| self.pieces.get(&words[cuts[i - 1]..cuts[i + 1]]).map(|id| (*id, i)))
            .min()
        {
            cuts.remove(at);
        }
        let mut ids: Vec<i64> = Vec::with_capacity(CONTEXT);
        for w in cuts.windows(2) {
            let piece = &words[w[0]..w[1]];
            match self.pieces.get(piece) {
                Some(id) => ids.push(*id),
                None => ids.extend(piece.bytes().map(|b| self.bytes[b as usize])),
            }
        }
        ids.truncate(CONTEXT - 1);
        ids.push(EOS);
        ids.resize(CONTEXT, PAD);
        ids
    }
}

enum Value<'a> {
    Int(u64),
    Bytes(&'a [u8]),
    Other,
}

struct Truncated;

/// The few parts of protobuf a SentencePiece file uses.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn next(&mut self) -> std::result::Result<Option<(u64, Value<'a>)>, Truncated> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let key = self.varint()?;
        let value = match key & 7 {
            0 => Value::Int(self.varint()?),
            1 => self.take(8).map(|_| Value::Other)?,
            2 => {
                let n = usize::try_from(self.varint()?).map_err(|_| Truncated)?;
                Value::Bytes(self.take(n)?)
            }
            5 => self.take(4).map(|_| Value::Other)?,
            _ => return Err(Truncated),
        };
        Ok(Some((key >> 3, value)))
    }

    fn take(&mut self, n: usize) -> std::result::Result<&'a [u8], Truncated> {
        let (head, tail) = self.0.split_at_checked(n).ok_or(Truncated)?;
        self.0 = tail;
        Ok(head)
    }

    fn varint(&mut self) -> std::result::Result<u64, Truncated> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.take(1)?[0];
            v |= u64::from(b & 0x7f) << shift;
            if b < 0x80 {
                return Ok(v);
            }
        }
        Err(Truncated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(text: &str, kind: u8) -> Vec<u8> {
        let mut p = vec![0x0a, text.len() as u8];
        p.extend(text.as_bytes());
        p.extend([0x15, 0, 0, 0, 0, 0x18, kind]);
        let mut out = vec![0x0a, p.len() as u8];
        out.extend(p);
        out
    }

    fn tiny() -> Vec<u8> {
        let list = [("<pad>", 3), ("<eos>", 3), ("<bos>", 3), ("<unk>", 2), ("<0xC3>", 6), ("<0xA9>", 6)];
        let normal = ["ab", "bc", "\u{2581}a", "abc", "a", "b", "c", "\u{2581}"];
        list.into_iter().chain(normal.map(|t| (t, 1))).flat_map(|(t, k)| piece(t, k)).collect()
    }

    #[test]
    fn the_lowest_id_merges_first_and_unknown_letters_become_bytes() {
        let t = Tokenizer::from_sentencepiece(&tiny()).unwrap();
        let ids = |s: &str| t.encode(s).into_iter().take_while(|&i| i != EOS).collect::<Vec<_>>();
        assert_eq!(ids("ABC"), [9], "lower case, then ab + c");
        assert_eq!(ids("  a   bc "), [10, 13, 7], "spaces collapse");
        assert_eq!(ids("aé"), [10, 4, 5]);
        assert_eq!(ids(""), [0i64; 0]);
        let long = t.encode(&"a b ".repeat(500));
        assert_eq!((long.len(), long[CONTEXT - 1]), (CONTEXT, EOS));
        assert_eq!(&t.encode("a")[..3], &[10, EOS, PAD]);
    }

    /// Expected ids: the `tokenizers` library with the tokenizer.json of SigLIP 2. `SELO_TOKENIZER_REFERENCE`
    /// adds a file of `text TAB ids` lines.
    #[test]
    fn the_real_tokenizer_matches_the_reference() {
        let dir = std::env::var_os("PELLI_CULL_MODELS").map(std::path::PathBuf::from);
        let dir = dir.unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../models").into());
        let Ok(file) = std::fs::read(dir.join("siglip2-tokenizer.model")) else {
            eprintln!("SKIP: models not downloaded");
            return;
        };
        let t = Tokenizer::from_sentencepiece(&file).unwrap();
        let expected: &[(&str, &[i64])] = &[
            ("신부 입장", &[237502, 237092, 74209, 237199]),
            ("bride bouquet", &[57928, 42783]),
            ("😀🎉 mariée", &[239061, 239548, 134378]),
            ("1234 5,678", &[235274, 235284, 235304, 235310, 235248, 235308, 235269, 235318, 235324, 235321]),
            ("𓀀", &[457, 364, 345, 345]),
        ];
        for (text, ids) in expected {
            let got = t.encode(text);
            assert_eq!((&got[..ids.len()], got[ids.len()]), (*ids, EOS), "{text}");
        }
        let Some(path) = std::env::var_os("SELO_TOKENIZER_REFERENCE") else { return };
        let mut wrong = 0;
        let lines = std::fs::read_to_string(path).unwrap();
        for (text, ids) in lines.lines().filter_map(|l| l.split_once('\t')) {
            let ids: Vec<i64> = ids.split(' ').map(|i| i.parse().unwrap()).collect();
            if t.encode(text) != ids {
                wrong += 1;
                eprintln!("{text}\n  {:?}\n  {ids:?}", t.encode(text));
            }
        }
        assert_eq!(wrong, 0, "of {}", lines.lines().count());
    }

    #[test]
    fn a_broken_tokenizer_file_is_an_error() {
        let whole = tiny();
        assert!(Tokenizer::from_sentencepiece(&whole[..whole.len() - 3]).is_err());
        assert!(Tokenizer::from_sentencepiece(b"").is_err());
        assert!(Tokenizer::from_sentencepiece(&[0xff; 40]).is_err());
    }

    #[test]
    fn constants_are_sane() {
        let norm = |from| constants(from, DIM).map(|x| x * x).sum::<f32>().sqrt();
        assert!((0.5..1.0).contains(&norm(0)) && (0.5..1.0).contains(&norm(DIM)), "{} {}", norm(0), norm(DIM));
        let mean: Vec<f32> = constants(0, DIM).collect();
        assert!((3.0..6.0).contains(&aesthetic(&mean).unwrap()), "{:?}", aesthetic(&mean));
        assert!(grouping(&mean).is_none(), "nothing is left of the mean itself");
        assert!(aesthetic(&[f32::NAN; DIM]).is_none());
    }

    #[test]
    fn the_whole_photo_is_squashed() {
        let (w, h) = (300u32, 200u32);
        let data: Vec<u8> =
            (0..w * h).flat_map(|i| if (i % w) < w / 3 { [255u8, 0, 0] } else { [0, 0, 255] }).collect();
        let t = preprocess(RgbView::new(w, h, &data).unwrap()).unwrap();
        let plane = SIZE * SIZE;
        assert_eq!(t.len(), 3 * plane);
        assert!((t[10] - 1.0).abs() < 0.02 && (t[2 * plane + 10] + 1.0).abs() < 0.02, "red to the top left corner");
        assert!((t[2 * plane + 200] - 1.0).abs() < 0.02);
        for (w, h) in [(1, 1), (5000, 1)] {
            let px = vec![9u8; 3 * w as usize];
            assert_eq!(preprocess(RgbView::new(w, h, &px).unwrap()).unwrap().len(), 3 * plane);
        }
    }

    #[test]
    fn normalize() {
        let mut v = vec![3.0, 4.0];
        assert!(l2_normalize(&mut v));
        assert!((v[0] - 0.6).abs() < 1e-6);
        assert!(!l2_normalize(&mut [0.0; 4]));
        assert!(!l2_normalize(&mut [f32::NAN, 1.0]));
    }
}
