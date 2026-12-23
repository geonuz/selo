//! DINOv2 is in fp16: its int8 export returns garbage on x86 (cosine 0.13 to fp32).

use crate::faces::{nms, Face};
use crate::imgproc::{resize, RgbView};
use crate::manifest;
use crate::runtime::{
    build_first, default_pool_size, gpu_or_cpu, output_f32, ModelOpts, ModelSource, Provider, SessionPool,
};
use crate::siglip::l2_normalize;
use crate::{guard, MlError, Result, RuntimeOptions};
use cull_types::{NormRect, SubjectKind, SubjectMask, SubjectObservation};
use fast_image_resize::{FilterType, ResizeAlg};
use ort::session::Session;
use ort::value::TensorRef;
use std::path::{Path, PathBuf};

pub(crate) const DINO: &str = "dinov2-b14";
pub(crate) const RFDETR: &str = "rfdetr-seg-s";
pub(crate) const RETINA: &str = "retinaface-r50";

const DINO_SIZE: usize = 224;
const DINO_DIM: usize = 768;
const DINO_DIMS: &[(&str, i64)] = &[("batch_size", 1), ("num_channels", 3), ("height", 224), ("width", 224)];
const IMAGENET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const IMAGENET_STD: [f32; 3] = [0.229, 0.224, 0.225];

const RFDETR_SIZE: usize = 384;
const RFDETR_QUERIES: usize = 100;
const RFDETR_CLASSES: usize = 91;
const RFDETR_MASK: usize = 96;
pub(crate) const RFDETR_SCORE: f32 = 0.5;
/// COCO category ids: person, then bird … giraffe.
const COCO_PERSON: usize = 1;
const COCO_ANIMALS: std::ops::RangeInclusive<usize> = 16..=25;
pub(crate) const SUBJECT_MIN_AREA: f32 = 0.01;

const RETINA_LONG: u32 = 1280;
const RETINA_STEPS: [usize; 3] = [8, 16, 32];
const RETINA_SIZES: [[f32; 2]; 3] = [[16.0, 32.0], [64.0, 128.0], [256.0, 512.0]];
const RETINA_MEAN_BGR: [f32; 3] = [104.0, 117.0, 123.0];
pub(crate) const RETINA_SCORE: f32 = 0.9;
const RETINA_NMS: f32 = 0.4;
const SAME_FACE_IOU: f32 = 0.3;
const RETINA_GROUP_FACES: usize = 3;
const RETINA_SMALL_FACE: f32 = 40.0 / 640.0;

const PARTIAL_SESSIONS: usize = 2;

pub struct MaximumModels {
    dino: SessionPool,
    rfdetr: SessionPool,
    retina: SessionPool,
    roomy: bool,
    tags: Vec<String>,
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<MaximumModels>();
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackFile {
    pub id: String,
    pub file: String,
    pub url: Option<String>,
    pub sha256: String,
    pub size: u64,
}

/// Every model the app downloads.
pub fn model_files() -> Vec<PackFile> {
    manifest::for_arch(manifest::arch())
        .map(|v| {
            v.into_iter()
                .map(|e| PackFile {
                    id: e.id.clone(),
                    file: e.file.clone(),
                    url: e.url.clone(),
                    sha256: e.sha256.clone(),
                    size: e.size,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Enough processor and memory for more photos at once.
fn roomy(memory_bytes: Option<u64>) -> bool {
    default_pool_size() >= 8 && memory_bytes.is_none_or(|m| m >= 12 << 30)
}

/// As fast as 4 sessions of one thread for half the memory (~400 MB a session).
fn dino_pool() -> (usize, usize) {
    (default_pool_size().min(2), 2)
}

fn verified(dir: &Path, id: &str) -> Result<(&'static str, PathBuf)> {
    match manifest::verify_file(dir, id)? {
        Some((e, path)) => Ok((e.tag.as_str(), path)),
        None => Err(MlError::MissingModel(manifest::entry(id).map(|e| e.file.clone()).unwrap_or_else(|_| id.into()))),
    }
}

impl MaximumModels {
    pub fn load(dir: &Path, opts: &RuntimeOptions) -> Result<MaximumModels> {
        guard("MaximumModels::load", || Self::load_inner(dir, opts))
    }

    fn load_inner(dir: &Path, opts: &RuntimeOptions) -> Result<MaximumModels> {
        manifest::set_cache_dir(opts.checksum_cache_dir.clone());
        let mut tags = Vec::new();
        let roomy = roomy(opts.memory_bytes);
        let heavy_threads = (default_pool_size() / if roomy { 3 } else { 2 }).clamp(1, 4);

        let mut load = |id: &'static str, label, tag_suffix: &str, cpu: ModelOpts<'_>, sessions| {
            let (tag, path) = verified(dir, id)?;
            let pool = gpu_or_cpu(label, ModelSource::File(path), opts.acceleration, &cpu, sessions)
                .map_err(|e| e.in_pack(id))?;
            tags.push(format!("{tag}{tag_suffix}"));
            Ok::<_, MlError>(pool)
        };
        let (dino_sessions, dino_threads) = dino_pool();
        let dino_opts = ModelOpts { dims: DINO_DIMS, ..ModelOpts::cpu(dino_threads) };
        let dino = load(DINO, "dinov2", "-sq", dino_opts, dino_sessions)?;
        let rfdetr = load(RFDETR, "rfdetr", "", ModelOpts::cpu(heavy_threads.min(2)), PARTIAL_SESSIONS)?;
        let retina = load(RETINA, "retinaface", "", ModelOpts::cpu(heavy_threads), PARTIAL_SESSIONS)?;

        Ok(MaximumModels { dino, rfdetr, retina, roomy, tags })
    }

    pub(crate) fn tags(&self) -> &[String] {
        &self.tags
    }

    /// On the CPU, more workers only wait for DINOv2, each holding a decoded photo in memory.
    pub fn max_workers(&self) -> usize {
        match self.dino.provider() {
            Provider::DirectMl => usize::MAX,
            Provider::Cpu if self.roomy => 8,
            Provider::Cpu => 4,
        }
    }

    pub fn prepare(&self, workers: usize) {
        let workers = workers.max(1);
        std::thread::scope(|s| {
            s.spawn(|| self.dino.warm(workers));
            s.spawn(|| self.rfdetr.warm(2));
            s.spawn(|| self.retina.warm(2));
        });
    }

    pub fn check(&self, progress: &dyn Fn(f32)) -> Result<()> {
        guard("MaximumModels::check", || {
            let refs = check_references()?;
            for (k, role) in Role::ALL.into_iter().enumerate() {
                let got = self.check_output(role).map_err(|e| e.in_pack(role.id()))?;
                expect_close(role, &got, &refs)?;
                progress((k + 1) as f32 / Role::ALL.len() as f32);
            }
            Ok(())
        })
    }

    pub fn check_outputs(&self) -> Result<Vec<(&'static str, Vec<f32>)>> {
        guard("MaximumModels::check_outputs", || {
            Role::ALL.into_iter().map(|r| Ok((r.id(), self.check_output(r)?))).collect()
        })
    }

    fn check_output(&self, role: Role) -> Result<Vec<f32>> {
        match role {
            Role::Dino => self.dino.with(|s| role.output(s)),
            Role::Rfdetr => self.rfdetr.with(|s| role.output(s)),
            Role::Retina => self.retina.with(|s| role.output(s)),
        }
    }

    pub(crate) fn dino_embed(&self, img: RgbView<'_>) -> Result<Vec<f32>> {
        let small = resize(img, DINO_SIZE as u32, DINO_SIZE as u32, ResizeAlg::Convolution(FilterType::CatmullRom))?;
        let input = normalized_chw(small.view(), IMAGENET_MEAN, IMAGENET_STD);
        let mut cls = self.dino.with(|s| dino_raw(s, &input))?;
        if !l2_normalize(&mut cls) {
            return Err(MlError::Runtime("dinov2: degenerate embedding".into()));
        }
        Ok(cls)
    }

    pub(crate) fn subject(&self, img: RgbView<'_>) -> Result<Option<SubjectObservation>> {
        let small = resize(img, RFDETR_SIZE as u32, RFDETR_SIZE as u32, ResizeAlg::Convolution(FilterType::Bilinear))?;
        let input = normalized_chw(small.view(), IMAGENET_MEAN, IMAGENET_STD);
        self.rfdetr.with(|s| {
            let t = TensorRef::from_array_view(([1usize, 3, RFDETR_SIZE, RFDETR_SIZE], &input[..]))
                .map_err(|e| MlError::Runtime(format!("rfdetr input: {e}")))?;
            let out = s.run(ort::inputs![t]).map_err(|e| MlError::Runtime(format!("rfdetr: {e}")))?;
            let labels = output_f32(&out, "labels", RFDETR_QUERIES * RFDETR_CLASSES)?;
            let masks = output_f32(&out, "masks", RFDETR_QUERIES * RFDETR_MASK * RFDETR_MASK)?;
            Ok(largest_instance(labels, masks))
        })
    }

    pub(crate) fn more_faces(&self, full: RgbView<'_>, work: RgbView<'_>, yunet: &[Face]) -> Result<Option<Vec<Face>>> {
        let long = full.w.max(full.h) as f32;
        let wanted = yunet.len() >= RETINA_GROUP_FACES || yunet.iter().any(|f| f.w.max(f.h) < RETINA_SMALL_FACE * long);
        if !wanted {
            return Ok(None);
        }
        let (sx, sy) = (full.w as f32 / work.w as f32, full.h as f32 / work.h as f32);
        let found = self.retina_detect(work)?;
        let new = found
            .into_iter()
            .map(|f| scale_face(f, sx, sy))
            .filter(|f| yunet.iter().all(|y| iou(y, f) <= SAME_FACE_IOU && !centre_inside(y, f)))
            .collect();
        Ok(Some(new))
    }

    fn retina_detect(&self, img: RgbView<'_>) -> Result<Vec<Face>> {
        let (w, h) = (img.w as usize, img.h as usize);
        if w.max(h) > RETINA_LONG as usize || w == 0 || h == 0 {
            return Ok(Vec::new());
        }
        let (pw, ph) = (w.div_ceil(32) * 32, h.div_ceil(32) * 32);
        let plane = pw * ph;
        let mut input = vec![0f32; 3 * plane];
        for y in 0..h {
            for (x, px) in img.data[y * w * 3..(y + 1) * w * 3].chunks_exact(3).enumerate() {
                let i = y * pw + x;
                input[i] = px[2] as f32 - RETINA_MEAN_BGR[0];
                input[plane + i] = px[1] as f32 - RETINA_MEAN_BGR[1];
                input[2 * plane + i] = px[0] as f32 - RETINA_MEAN_BGR[2];
            }
        }
        let priors = retina_priors(ph, pw);
        let n = priors.len();
        self.retina.with(|s| {
            let t = TensorRef::from_array_view(([1usize, 3, ph, pw], &input[..]))
                .map_err(|e| MlError::Runtime(format!("retinaface input: {e}")))?;
            let out = s.run(ort::inputs![t]).map_err(|e| MlError::Runtime(format!("retinaface: {e}")))?;
            let loc = output_f32(&out, "loc", 4 * n)?;
            let conf = output_f32(&out, "conf", 2 * n)?;
            let lm = output_f32(&out, "landms", 10 * n)?;
            Ok(retina_decode(&priors, loc, conf, lm, pw as f32, ph as f32))
        })
    }
}

static CHECK_JSON: &str = include_str!("../assets/maximum-check.json");

fn pattern(c: usize, h: usize, w: usize, scale: f32) -> Vec<f32> {
    let mut v = vec![0f32; c * h * w];
    for k in 0..c {
        for y in 0..h {
            for x in 0..w {
                v[(k * h + y) * w + x] =
                    scale * (0.05 * (x as f32 + 1.0) * (k as f32 + 1.0)).sin() * (0.07 * (y as f32 + 1.0)).cos();
            }
        }
    }
    v
}

pub(crate) fn correlation(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (ma, mb) = (a.iter().sum::<f32>() / a.len() as f32, b.iter().sum::<f32>() / b.len() as f32);
    let (mut ab, mut aa, mut bb) = (0f32, 0f32, 0f32);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (x - ma, y - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    let d = (aa * bb).sqrt();
    if d > 0.0 && d.is_finite() {
        ab / d
    } else {
        0.0
    }
}

const MIN_CORRELATION: f32 = 0.99;

fn expect_close(role: Role, got: &[f32], refs: &References) -> Result<()> {
    let id = role.id();
    let reference = refs
        .get(role.family())
        .ok_or_else(|| MlError::Runtime(format!("maximum-check.json: no reference for {}", role.family())))?;
    let c = correlation(got, reference);
    let min = MIN_CORRELATION;
    log::info!("cull-ml: maximum pack check {id}: correlation {c:.5} (at least {min})");
    if c >= min {
        Ok(())
    } else {
        Err(MlError::Pack {
            model: id.to_string(),
            message: format!("wrong results (correlation {c:.3} with the reference, at least {min} expected)"),
        })
    }
}

pub type References = std::collections::BTreeMap<String, Vec<f32>>;

pub fn check_references() -> Result<References> {
    #[derive(serde::Deserialize)]
    struct Json {
        references: References,
    }
    serde_json::from_str::<Json>(CHECK_JSON)
        .map(|j| j.references)
        .map_err(|e| MlError::Runtime(format!("maximum-check.json: {e}")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Dino,
    Rfdetr,
    Retina,
}

impl Role {
    const ALL: [Role; 3] = [Role::Dino, Role::Rfdetr, Role::Retina];

    fn id(self) -> &'static str {
        match self {
            Role::Dino => DINO,
            Role::Rfdetr => RFDETR,
            Role::Retina => RETINA,
        }
    }

    fn of(name: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.id() == name || r.family() == name)
    }

    fn family(self) -> &'static str {
        match self {
            Role::Dino => "dinov2",
            Role::Rfdetr => "rfdetr",
            Role::Retina => "retinaface",
        }
    }

    fn output(self, s: &mut Session) -> Result<Vec<f32>> {
        match self {
            Role::Dino => {
                let image = pattern(3, DINO_SIZE, DINO_SIZE, 1.5);
                Ok(dino_raw(s, &image)?.iter().step_by(12).copied().collect())
            }
            Role::Rfdetr => {
                let input = pattern(3, RFDETR_SIZE, RFDETR_SIZE, 1.5);
                let t = TensorRef::from_array_view(([1usize, 3, RFDETR_SIZE, RFDETR_SIZE], &input[..]))
                    .map_err(|e| MlError::Runtime(format!("rfdetr input: {e}")))?;
                let out = s.run(ort::inputs![t]).map_err(|e| MlError::Runtime(format!("rfdetr: {e}")))?;
                let l = output_f32(&out, "labels", RFDETR_QUERIES * RFDETR_CLASSES)?;
                // Per class: the order of the queries changes with the precision.
                Ok((0..64)
                    .map(|c| {
                        (0..RFDETR_QUERIES).map(|q| l[q * RFDETR_CLASSES + c]).sum::<f32>() / RFDETR_QUERIES as f32
                    })
                    .collect())
            }
            Role::Retina => {
                let input = pattern(3, 64, 96, 50.0);
                let t = TensorRef::from_array_view(([1usize, 3, 64, 96], &input[..]))
                    .map_err(|e| MlError::Runtime(format!("retinaface input: {e}")))?;
                let out = s.run(ort::inputs![t]).map_err(|e| MlError::Runtime(format!("retinaface: {e}")))?;
                Ok(output_f32(&out, "loc", 64)?[..64].to_vec())
            }
        }
    }
}

pub fn check_file_outputs(name: &str, path: &Path) -> Result<(&'static str, Vec<f32>)> {
    guard("check_file_outputs", || {
        let role = Role::of(name).ok_or_else(|| MlError::Runtime(format!("{name}: not a model of the pack")))?;
        let threads = default_pool_size().clamp(1, 4);
        let dims = if role == Role::Dino { DINO_DIMS } else { &[] };
        let o = ModelOpts { dims, ..ModelOpts::cpu(threads) };
        let (mut s, _) = build_first("check", ModelSource::File(path.to_path_buf()), None, &o)?;
        Ok((role.family(), role.output(&mut s)?))
    })
}

/// The correlation with the reference, and the least one accepted.
pub fn check_model_file(name: &str, path: &Path) -> Result<(f32, f32)> {
    let (family, got) = check_file_outputs(name, path)?;
    let refs = check_references()?;
    let reference = refs.get(family).ok_or_else(|| MlError::Runtime(format!("no reference for {family}")))?;
    Ok((correlation(&got, reference), MIN_CORRELATION))
}

fn dino_raw(s: &mut Session, input: &[f32]) -> Result<Vec<f32>> {
    let t = TensorRef::from_array_view(([1usize, 3, DINO_SIZE, DINO_SIZE], input))
        .map_err(|e| MlError::Runtime(format!("dinov2 input: {e}")))?;
    let out = s.run(ort::inputs![t]).map_err(|e| MlError::Runtime(format!("dinov2: {e}")))?;
    Ok(output_f32(&out, "last_hidden_state", DINO_DIM)?[..DINO_DIM].to_vec())
}

fn normalized_chw(img: RgbView<'_>, mean: [f32; 3], std: [f32; 3]) -> Vec<f32> {
    let plane = (img.w * img.h) as usize;
    let mut out = vec![0f32; 3 * plane];
    for (i, px) in img.data.chunks_exact(3).take(plane).enumerate() {
        for c in 0..3 {
            out[c * plane + i] = (px[c] as f32 / 255.0 - mean[c]) / std[c];
        }
    }
    out
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

fn largest_instance(labels: &[f32], masks: &[f32]) -> Option<SubjectObservation> {
    let mut best: Option<(usize, SubjectKind, f32, usize)> = None;
    let side = RFDETR_MASK * RFDETR_MASK;
    for q in 0..RFDETR_QUERIES {
        let row = &labels[q * RFDETR_CLASSES..(q + 1) * RFDETR_CLASSES];
        let person = sigmoid(row[COCO_PERSON]);
        let animal = COCO_ANIMALS.map(|c| sigmoid(row[c])).fold(0f32, f32::max);
        let (kind, score) =
            if person >= animal { (SubjectKind::Person, person) } else { (SubjectKind::Animal, animal) };
        if score.is_nan() || score < RFDETR_SCORE {
            continue;
        }
        let pixels = masks[q * side..(q + 1) * side].iter().filter(|&&v| v > 0.0).count();
        if best.is_none_or(|b| pixels > b.3) {
            best = Some((q, kind, score, pixels));
        }
    }
    let (q, kind, score, pixels) = best?;
    let area_ratio = pixels as f32 / side as f32;
    if area_ratio < SUBJECT_MIN_AREA {
        return None;
    }
    let data: Vec<bool> = masks[q * side..(q + 1) * side].iter().map(|&v| v > 0.0).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (RFDETR_MASK, RFDETR_MASK, 0, 0);
    for (i, &on) in data.iter().enumerate() {
        if on {
            let (x, y) = (i % RFDETR_MASK, i / RFDETR_MASK);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
    }
    let n = RFDETR_MASK as f32;
    Some(SubjectObservation {
        kind,
        score,
        bbox: NormRect { x: x0 as f32 / n, y: y0 as f32 / n, w: (x1 - x0) as f32 / n, h: (y1 - y0) as f32 / n },
        area_ratio,
        sharpness: None,
        ev_over: None,
        mask: Some(SubjectMask { width: RFDETR_MASK as u32, height: RFDETR_MASK as u32, data }),
    })
}

/// In the network's order: stride, row, column, size.
fn retina_priors(h: usize, w: usize) -> Vec<[f32; 4]> {
    let mut out = Vec::new();
    for (s, sizes) in RETINA_STEPS.iter().zip(RETINA_SIZES) {
        let (fh, fw) = (h.div_ceil(*s), w.div_ceil(*s));
        for i in 0..fh {
            for j in 0..fw {
                for m in sizes {
                    out.push([
                        (j as f32 + 0.5) * *s as f32 / w as f32,
                        (i as f32 + 0.5) * *s as f32 / h as f32,
                        m / w as f32,
                        m / h as f32,
                    ]);
                }
            }
        }
    }
    out
}

/// Box variances: 0.1 and 0.2.
fn retina_decode(priors: &[[f32; 4]], loc: &[f32], conf: &[f32], lm: &[f32], w: f32, h: f32) -> Vec<Face> {
    let mut faces = Vec::new();
    for (k, p) in priors.iter().enumerate() {
        let score = conf[2 * k + 1];
        if score.is_nan() || score <= RETINA_SCORE {
            continue;
        }
        let l = &loc[4 * k..4 * k + 4];
        let cx = p[0] + l[0] * 0.1 * p[2];
        let cy = p[1] + l[1] * 0.1 * p[3];
        let bw = p[2] * (l[2] * 0.2).clamp(-10.0, 10.0).exp();
        let bh = p[3] * (l[3] * 0.2).clamp(-10.0, 10.0).exp();
        let mut kps = [[0f32; 2]; 5];
        for (j, kp) in kps.iter_mut().enumerate() {
            *kp = [(p[0] + lm[10 * k + 2 * j] * 0.1 * p[2]) * w, (p[1] + lm[10 * k + 2 * j + 1] * 0.1 * p[3]) * h];
        }
        let face = Face { score, x: (cx - bw / 2.0) * w, y: (cy - bh / 2.0) * h, w: bw * w, h: bh * h, kps };
        if [face.x, face.y, face.w, face.h].iter().all(|v| v.is_finite()) && kps.iter().flatten().all(|v| v.is_finite())
        {
            faces.push(face);
        }
    }
    nms(faces, RETINA_NMS)
}

fn scale_face(mut f: Face, sx: f32, sy: f32) -> Face {
    f.x *= sx;
    f.y *= sy;
    f.w *= sx;
    f.h *= sy;
    for k in &mut f.kps {
        k[0] *= sx;
        k[1] *= sy;
    }
    f
}

fn iou(a: &Face, b: &Face) -> f32 {
    let ix = ((a.x + a.w).min(b.x + b.w) - a.x.max(b.x)).max(0.0);
    let iy = ((a.y + a.h).min(b.y + b.h) - a.y.max(b.y)).max(0.0);
    let inter = ix * iy;
    let union = a.w * a.h + b.w * b.h - inter;
    if union > 0.0 {
        inter / union
    } else {
        0.0
    }
}

fn centre_inside(a: &Face, b: &Face) -> bool {
    let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    cx >= a.x && cx <= a.x + a.w && cy >= a.y && cy <= a.y + a.h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priors_match_the_network_layout() {
        let p = retina_priors(64, 96);
        assert_eq!(p.len(), 2 * (8 * 12 + 4 * 6 + 2 * 3));
        assert_eq!(p[0], [4.0 / 96.0, 4.0 / 64.0, 16.0 / 96.0, 16.0 / 64.0]);
        assert_eq!(p[1][2], 32.0 / 96.0);
        assert_eq!(p[2][0], 12.0 / 96.0, "next column");
    }

    #[test]
    fn decoding_a_single_anchor() {
        let priors = retina_priors(64, 96);
        let n = priors.len();
        let (mut loc, mut conf, lm) = (vec![0f32; 4 * n], vec![0f32; 2 * n], vec![0f32; 10 * n]);
        conf[2 * 5 + 1] = 0.97;
        loc[4 * 5 + 2] = 1.0;
        let faces = retina_decode(&priors, &loc, &conf, &lm, 96.0, 64.0);
        assert_eq!(faces.len(), 1);
        let f = faces[0];
        let p = priors[5];
        assert!((f.x + f.w / 2.0 - p[0] * 96.0).abs() < 1e-3);
        assert!((f.w - p[2] * 96.0 * 0.2f32.exp()).abs() < 1e-3);
        assert!((f.h - p[3] * 64.0).abs() < 1e-3);
        assert_eq!(f.kps[0], [p[0] * 96.0, p[1] * 64.0]);
    }

    #[test]
    fn the_largest_person_or_animal_is_the_subject() {
        let side = RFDETR_MASK * RFDETR_MASK;
        let mut labels = vec![-10f32; RFDETR_QUERIES * RFDETR_CLASSES];
        let mut masks = vec![-1f32; RFDETR_QUERIES * side];
        labels[3 * RFDETR_CLASSES + COCO_PERSON] = 3.0;
        for y in 10..40 {
            for x in 20..40 {
                masks[3 * side + y * RFDETR_MASK + x] = 1.0;
            }
        }
        labels[7 * RFDETR_CLASSES + 18] = -0.5;
        masks[7 * side..8 * side].fill(1.0);
        labels[9 * RFDETR_CLASSES + 40] = 5.0;
        masks[9 * side..10 * side].fill(1.0);
        let s = largest_instance(&labels, &masks).expect("subject");
        assert_eq!(s.kind, SubjectKind::Person);
        assert!((s.area_ratio - 600.0 / side as f32).abs() < 1e-6);
        let n = RFDETR_MASK as f32;
        assert_eq!(s.bbox, NormRect { x: 20.0 / n, y: 10.0 / n, w: 20.0 / n, h: 30.0 / n });
        let m = s.mask.unwrap();
        assert!(m.contains(30.5 / n, 20.5 / n) && !m.contains(0.5 / n, 0.5 / n));
        let mut tiny = vec![-1f32; RFDETR_QUERIES * side];
        tiny[3 * side] = 1.0;
        assert!(largest_instance(&labels, &tiny).is_none());
    }

    #[test]
    fn every_model_has_its_reference() {
        let refs = check_references().unwrap();
        let mut families: Vec<&str> = Role::ALL.iter().map(|r| r.family()).collect();
        families.sort();
        assert_eq!(refs.keys().map(String::as_str).collect::<Vec<_>>(), families);
        assert!(refs.values().all(|v| v.len() == 64 && v.iter().all(|x| x.is_finite())));
        for arch in ["arm64", "x64"] {
            let pack: Vec<String> =
                manifest::bundle_for("maximum", arch).unwrap().iter().map(|e| e.id.clone()).collect();
            assert!(Role::ALL.iter().all(|r| pack.iter().any(|id| id == r.id())), "{arch}: {pack:?}");
        }
        let here: Vec<&str> = Role::ALL.iter().map(|r| r.id()).collect();
        for e in manifest::bundle_for("maximum", manifest::arch()).unwrap() {
            assert!(here.contains(&e.id.as_str()), "{}", e.id);
        }
    }

    #[test]
    fn roles_by_id_or_family() {
        assert_eq!(Role::of("dinov2"), Some(Role::Dino));
        assert_eq!(Role::of(DINO), Some(Role::Dino));
        assert_eq!(Role::of("yunet"), None);
    }

    #[test]
    fn correlation_and_pattern() {
        assert!((correlation(&[1.0, 2.0, 3.0], &[2.0, 4.0, 6.5]) - 1.0).abs() < 0.01);
        assert!(correlation(&[1.0, 2.0, 3.0], &[3.0, 2.0, 1.0]) < -0.99);
        assert_eq!(correlation(&[1.0], &[]), 0.0);
        let p = pattern(3, 2, 2, 1.5);
        assert!((p[0] - 1.5 * 0.05f32.sin() * 0.07f32.cos()).abs() < 1e-6);
    }
}
