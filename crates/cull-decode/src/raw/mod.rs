mod cr3;
mod fallback;
mod raf;
mod tiff_raw;

#[cfg(test)]
pub(crate) mod test_uuids {
    pub(crate) use super::cr3::{UUID_CANON as CANON, UUID_PREVIEW as PREVIEW, UUID_XMP as XMP};
}

use crate::exif::MetaBuilder;
use crate::fault::{FResult, Fault};
use crate::jpeg::{self, JpegHeader};
use crate::source::ByteSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Container {
    Tiff,
    Cr3,
    Heif,
    Raf,
    Jpeg,
    Png,
    Unknown,
}

pub(crate) fn sniff(head: &[u8]) -> Container {
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Container::Jpeg;
    }
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Container::Png;
    }
    if head.starts_with(b"FUJIFILMCCD-RAW") {
        return Container::Raf;
    }
    if crate::tiff::sniff(head).is_some() {
        return Container::Tiff;
    }
    if head.get(4..8) == Some(b"ftyp") {
        let brand = head.get(8..12).unwrap_or_default();
        if brand == b"crx " {
            return Container::Cr3;
        }
        return Container::Heif;
    }
    Container::Unknown
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    Structure,
    MakerNote,
    Scan,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Candidate {
    pub offset: u64,
    pub len: u64,
    pub alt_offset: Option<u64>,
    pub rgb: Option<(u32, u32)>,
    pub origin: Origin,
}

impl Candidate {
    pub(crate) fn jpeg(offset: u64, len: u64) -> Candidate {
        Candidate { offset, len, alt_offset: None, rgb: None, origin: Origin::Structure }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewFormat {
    Jpeg,
    Rgb8,
}

#[derive(Debug, Clone)]
pub(crate) struct Preview {
    pub offset: u64,
    pub len: u64,
    pub width: u32,
    pub height: u32,
    pub format: PreviewFormat,
    pub origin: Origin,
    pub header: Option<JpegHeader>,
}

impl Preview {
    pub(crate) fn pixels(&self) -> u64 {
        self.width as u64 * self.height as u64
    }
}

#[derive(Debug, Default)]
pub(crate) struct RawProbe {
    pub previews: Vec<Preview>,
    pub meta: MetaBuilder,
    pub unsupported: Option<String>,
    pub exif_in_preview: bool,
}

impl RawProbe {
    pub(crate) fn largest(&self) -> Option<&Preview> {
        self.previews.iter().max_by_key(|p| (p.pixels(), p.format == PreviewFormat::Jpeg, std::cmp::Reverse(p.len)))
    }

    pub(crate) fn cheapest_for(&self, min_long_edge: u32) -> Option<&Preview> {
        let long = |p: &Preview| p.width.max(p.height);
        let cost = |p: &Preview| -> u64 {
            match p.format {
                PreviewFormat::Rgb8 => p.len,
                PreviewFormat::Jpeg => {
                    let d = jpeg::scale_denominator(long(p), min_long_edge);
                    let (w, h) = jpeg::scaled_size(p.width, p.height, d);
                    // In compressed-byte units, fitted with `examples/bench_decode.rs`.
                    p.len + p.pixels() / 10 + (w as u64 * h as u64) * 4 / 5
                }
            }
        };
        let sufficient = self.previews.iter().filter(|p| long(p) >= min_long_edge);
        sufficient.min_by_key(|p| cost(p)).or_else(|| self.largest())
    }
}

pub(crate) fn probe(src: &mut dyn ByteSource, allow_scan: bool) -> FResult<RawProbe> {
    let head = src.read_upto(0, 64)?;
    let mut probe = RawProbe::default();
    let mut cands = Vec::new();
    let container = sniff(&head);
    match container {
        Container::Tiff => tiff_raw::probe(src, &mut probe, &mut cands)?,
        Container::Cr3 => cr3::probe(src, &mut probe, &mut cands)?,
        Container::Raf => raf::probe(src, &mut probe, &mut cands)?,
        Container::Jpeg => cands.push(Candidate::jpeg(0, src.len())),
        Container::Heif => {
            return Err(Fault::Unsupported("HEIF/HEVC images are not supported".into()));
        }
        Container::Png | Container::Unknown => {}
    }
    for n in &probe.meta.note_previews {
        cands.push(Candidate {
            offset: n.offset,
            len: n.len,
            alt_offset: n.alt_offset,
            rgb: None,
            origin: Origin::MakerNote,
        });
    }
    probe.previews = validate(src, &cands);

    let best_long = probe.largest().map_or(0, |p| p.width.max(p.height));
    if allow_scan && best_long < 400 {
        log::debug!("no structured preview >= 400 px, scanning the file");
        for p in fallback::scan(src)? {
            if !probe.previews.iter().any(|q| q.offset == p.offset) {
                probe.previews.push(p);
            }
        }
    }

    if let Some(p) = probe.largest() {
        probe.meta.preview_dims = Some((p.width, p.height));
    }
    let m = &probe.meta;
    if probe.exif_in_preview || !m.has_core() || m.iso.is_none() || m.exposure.is_none() {
        let exif = probe
            .previews
            .iter()
            .filter_map(|p| p.header.as_ref().and_then(|h| h.exif).map(|e| (p.pixels(), e)))
            .max_by_key(|(px, _)| *px)
            .map(|(_, e)| e);
        if let Some((off, len)) = exif {
            if let Ok(bytes) = src.read_at(off, len.min(crate::tiff::MAX_VALUE)) {
                probe.meta.read_tiff_bytes(&bytes);
            }
        }
    }
    Ok(probe)
}

fn validate(src: &mut dyn ByteSource, cands: &[Candidate]) -> Vec<Preview> {
    let file_len = src.len();
    let mut out: Vec<Preview> = Vec::new();
    for c in cands {
        if out.iter().any(|p| p.offset == c.offset) {
            continue;
        }
        if let Some((w, h)) = c.rgb {
            let need = w as u64 * h as u64 * 3;
            if w > 0 && h > 0 && c.len >= need && crate::source::check_range(c.offset, need, file_len).is_ok() {
                out.push(Preview {
                    offset: c.offset,
                    len: need,
                    width: w,
                    height: h,
                    format: PreviewFormat::Rgb8,
                    origin: c.origin,
                    header: None,
                });
            }
            continue;
        }
        for off in std::iter::once(c.offset).chain(c.alt_offset) {
            if c.len < 64 || crate::source::check_range(off, c.len, file_len).is_err() {
                continue;
            }
            match jpeg::read_header(src, off, c.len) {
                Ok(h) => {
                    out.push(Preview {
                        offset: off,
                        len: c.len,
                        width: h.width,
                        height: h.height,
                        format: PreviewFormat::Jpeg,
                        origin: c.origin,
                        header: Some(h),
                    });
                    break;
                }
                Err(e) => log::trace!("candidate at {off} rejected: {e:?}"),
            }
        }
    }
    out
}
