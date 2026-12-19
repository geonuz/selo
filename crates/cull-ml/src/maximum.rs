//! DINOv2 stays in fp32: its int8 export returns garbage on x86 (cosine 0.13 to fp32). Nothing runs on
//! the Neural Engine, whose fp16 path silently returns wrong values for these models.

use crate::clip::{self, ClipText, ClipVision};
use crate::faces::{nms, Face};
use crate::imgproc::{resize, RgbView};
use crate::manifest;
use crate::runtime::{
    build_first, compiled_accelerators, default_pool_size, output_f32, CoreMlUnits, ModelOpts, ModelSource, Provider,
    SessionPool,
};
use crate::{guard, Acceleration, MlError, Result, RuntimeOptions};
use cull_types::{NormRect, SubjectKind, SubjectMask, SubjectObservation};
use fast_image_resize::{FilterType, ResizeAlg};
use ort::session::Session;
use ort::value::TensorRef;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(crate) const DINO: &str = "dinov2-b14-fp32";
pub(crate) const CLIP_VISION: &str = "clip-l14-vision-int8";
pub(crate) const CLIP_TEXT: &str = "clip-l14-text";
pub(crate) const RFDETR: &str = "rfdetr-seg-s";
pub(crate) const RETINA: &str = "retinaface-r50";

const DINO_SIZE: usize = 224;
const DINO_DIM: usize = 768;
const DINO_DIMS: &[(&str, i64)] = &[("batch_size", 1), ("num_channels", 3), ("height", 224), ("width", 224)];
const CLIP_DIMS: &[(&str, i64)] = &[("batch_size", 1), ("num_channels", 3), ("height", 224), ("width", 224)];
const TEXT_DIMS: &[(&str, i64)] = &[("batch_size", 1), ("sequence_length", 77)];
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

const DINO_TAG: &str = "sq";

pub struct MaximumText {
    model: ClipText,
}

impl MaximumText {
    pub fn load(dir: &Path, opts: &RuntimeOptions) -> Result<MaximumText> {
        guard("MaximumText::load", || {
            manifest::set_cache_dir(opts.checksum_cache_dir.clone());
            let (_, path) = verified(dir, CLIP_TEXT)?;
            Self::from_file(path, heavy_pool(opts.memory_bytes).1.max(2))
        })
    }

    fn from_file(path: PathBuf, threads: usize) -> Result<MaximumText> {
        let o = ModelOpts { dims: TEXT_DIMS, ..ModelOpts::cpu(threads) };
        let (session, _) = build_first("clip-l14-text", ModelSource::File(path), None, &o)?;
        Ok(MaximumText {
            model: ClipText {
                session: Mutex::new(session),
                tokenizer: instant_clip_tokenizer::Tokenizer::new(),
                dim: clip::L14_DIM,
            },
        })
    }

    pub fn embed_text(&self, text: &str) -> Result<Vec<f32>> {
        guard("embed_text", || self.model.embed(text))
    }
}

pub struct MaximumModels {
    dino: SessionPool,
    clip: ClipVision,
    rfdetr: Option<SessionPool>,
    retina: Option<SessionPool>,
    text_path: PathBuf,
    text_threads: usize,
    heavy_sessions: usize,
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
    pub optional: bool,
}

pub fn maximum_pack_files() -> Vec<PackFile> {
    manifest::bundle("maximum")
        .map(|v| {
            v.into_iter()
                .map(|e| PackFile {
                    id: e.id.clone(),
                    file: e.file.clone(),
                    url: e.url.clone(),
                    sha256: e.sha256.clone(),
                    size: e.size,
                    optional: matches!(e.id.as_str(), RFDETR | RETINA),
                })
                .collect()
        })
        .unwrap_or_default()
}

const RETIRED_PACK_FILES: &[&str] = &["dinov2-base-int8.onnx"];

pub fn stale_pack_files() -> Vec<String> {
    let here: Vec<String> = maximum_pack_files().into_iter().map(|f| f.file).collect();
    let mut stale: Vec<String> = manifest::entries()
        .map(|all| {
            all.iter().filter(|e| e.bundle == "maximum" && !here.contains(&e.file)).map(|e| e.file.clone()).collect()
        })
        .unwrap_or_default();
    stale.extend(RETIRED_PACK_FILES.iter().map(|f| f.to_string()).filter(|f| !here.contains(f)));
    stale
}

fn heavy_pool(memory_bytes: Option<u64>) -> (usize, usize) {
    let cores = default_pool_size();
    let big = cores >= 8 && memory_bytes.is_none_or(|m| m >= 12 << 30);
    let sessions = if big { 3 } else { 2 };
    (sessions, (cores / sessions).clamp(1, 4))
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

fn optional_verified(dir: &Path, id: &str) -> Result<Option<(&'static str, PathBuf)>> {
    Ok(manifest::verify_file(dir, id)?.map(|(e, path)| (e.tag.as_str(), path)))
}

impl MaximumModels {
    pub fn load(dir: &Path, opts: &RuntimeOptions) -> Result<MaximumModels> {
        guard("MaximumModels::load", || Self::load_inner(dir, opts))
    }

    fn load_inner(dir: &Path, opts: &RuntimeOptions) -> Result<MaximumModels> {
        manifest::set_cache_dir(opts.checksum_cache_dir.clone());
        let mut tags = Vec::new();
        let (heavy, heavy_threads) = heavy_pool(opts.memory_bytes);

        let (tag, path) = verified(dir, DINO)?;
        let (dino_sessions, dino_threads) = dino_pool();
        let o = ModelOpts { dims: DINO_DIMS, ..ModelOpts::cpu(dino_threads) };
        let (first, spec) = build_first("dinov2", ModelSource::File(path), None, &o).map_err(|e| e.in_pack(DINO))?;
        let dino = SessionPool::new(first, spec, None, dino_sessions);
        tags.push(format!("{tag}-{DINO_TAG}"));

        let (tag, path) = verified(dir, CLIP_VISION)?;
        let prepacked = ort::session::builder::PrepackedWeights::new();
        let o = ModelOpts { dims: CLIP_DIMS, prepacked: Some(&prepacked), ..ModelOpts::cpu(heavy_threads) };
        let (first, spec) =
            build_first("clip-l14", ModelSource::File(path), None, &o).map_err(|e| e.in_pack(CLIP_VISION))?;
        let clip = ClipVision { pool: SessionPool::new(first, spec, Some(prepacked), heavy), dim: clip::L14_DIM };
        tags.push(format!("{tag}-{}", clip::PREPROCESS_TAG));
        tags.push("laion-v2-l14".to_string());

        let (_, text_path) = verified(dir, CLIP_TEXT)?;

        let rfdetr = if let Some((tag, path)) = optional_verified(dir, RFDETR)? {
            let accels: Vec<Provider> = match opts.acceleration {
                Acceleration::Accelerator => compiled_accelerators(),
                _ => Vec::new(),
            };
            let o = ModelOpts {
                candidates: &accels,
                cache_dir: opts.accelerator_cache_dir.as_deref(),
                coreml_units: CoreMlUnits::CpuAndGpu,
                ..ModelOpts::cpu(heavy_threads.min(2))
            };
            let (first, spec) =
                build_first("rfdetr", ModelSource::File(path), None, &o).map_err(|e| e.in_pack(RFDETR))?;
            tags.push(tag.to_string());
            Some(SessionPool::new(first, spec, None, PARTIAL_SESSIONS))
        } else {
            log::info!(
                "cull-ml: optional maximum model {RFDETR} not installed; continuing with DINOv2 + CLIP ViT-L/14"
            );
            None
        };

        let retina = if let Some((tag, path)) = optional_verified(dir, RETINA)? {
            let (first, spec) =
                build_first("retinaface", ModelSource::File(path), None, &ModelOpts::cpu(heavy_threads))
                    .map_err(|e| e.in_pack(RETINA))?;
            tags.push(tag.to_string());
            Some(SessionPool::new(first, spec, None, PARTIAL_SESSIONS))
        } else {
            log::info!("cull-ml: optional maximum model {RETINA} not installed; using YuNet for group faces");
            None
        };

        Ok(MaximumModels {
            dino,
            clip,
            rfdetr,
            retina,
            text_path,
            text_threads: heavy_threads.max(2),
            heavy_sessions: heavy,
            tags,
        })
    }

    pub(crate) fn tags(&self) -> &[String] {
        &self.tags
    }

    /// More workers only wait for CLIP L/14, each holding a decoded photo in memory.
    pub fn max_workers(&self) -> usize {
        if self.heavy_sessions >= 3 {
            8
        } else {
            4
        }
    }

    pub fn prepare(&self, workers: usize) {
        let workers = workers.max(1);
        std::thread::scope(|s| {
            s.spawn(|| self.dino.warm(workers));
            s.spawn(|| self.clip.pool.warm(workers));
            if let Some(rfdetr) = &self.rfdetr {
                s.spawn(move || rfdetr.warm(2));
            }
            if let Some(retina) = &self.retina {
                s.spawn(move || retina.warm(2));
            }
        });
    }

    fn active_roles(&self) -> Vec<Role> {
        let mut roles = vec![Role::Dino, Role::ClipVision];
        if self.rfdetr.is_some() {
            roles.push(Role::Rfdetr);
        }
        if self.retina.is_some() {
            roles.push(Role::Retina);
        }
        roles.push(Role::ClipText);
        roles
    }

    pub fn check(&self, progress: &dyn Fn(f32)) -> Result<()> {
        guard("MaximumModels::check", || {
            let refs = check_references()?;
            let roles = self.active_roles();
            for (k, role) in roles.iter().enumerate() {
                let got = self.check_output(*role).map_err(|e| e.in_pack(role.id()))?;
                expect_close(*role, &got, &refs)?;
                progress((k + 1) as f32 / roles.len() as f32);
            }
            Ok(())
        })
    }

    pub fn check_outputs(&self) -> Result<Vec<(&'static str, Vec<f32>)>> {
        guard("MaximumModels::check_outputs", || {
            self.active_roles().into_iter().map(|r| Ok((r.id(), self.check_output(r)?))).collect()
        })
    }

    fn check_output(&self, role: Role) -> Result<Vec<f32>> {
        match role {
            Role::Dino => self.dino.with(|s| role.output(s)),
            Role::ClipVision => self.clip.pool.with(|s| role.output(s)),
            Role::Rfdetr => {
                self.rfdetr.as_ref().ok_or_else(|| MlError::MissingModel(RFDETR.into()))?.with(|s| role.output(s))
            }
            Role::Retina => {
                self.retina.as_ref().ok_or_else(|| MlError::MissingModel(RETINA.into()))?.with(|s| role.output(s))
            }
            Role::ClipText => {
                let text = MaximumText::from_file(self.text_path.clone(), self.text_threads)?;
                text_output(&text)
            }
        }
    }

    pub(crate) fn dino_embed(&self, img: RgbView<'_>) -> Result<Vec<f32>> {
        let small = resize(img, DINO_SIZE as u32, DINO_SIZE as u32, ResizeAlg::Convolution(FilterType::CatmullRom))?;
        let input = normalized_chw(small.view(), IMAGENET_MEAN, IMAGENET_STD);
        let mut cls = self.dino.with(|s| dino_raw(s, &input))?;
        if !clip::l2_normalize(&mut cls) {
            return Err(MlError::Runtime("dinov2: degenerate embedding".into()));
        }
        Ok(cls)
    }

    pub(crate) fn clip_embed(&self, img: RgbView<'_>) -> Result<(Vec<f32>, Option<f32>)> {
        let e = self.clip.embed(img)?;
        let a = clip::aesthetic_l14(&e);
        Ok((e, a))
    }

    pub(crate) fn subject(&self, img: RgbView<'_>) -> Result<Option<SubjectObservation>> {
        let Some(rfdetr) = &self.rfdetr else { return Ok(None) };
        let small = resize(img, RFDETR_SIZE as u32, RFDETR_SIZE as u32, ResizeAlg::Convolution(FilterType::Bilinear))?;
        let input = normalized_chw(small.view(), IMAGENET_MEAN, IMAGENET_STD);
        rfdetr.with(|s| {
            let t = TensorRef::from_array_view(([1usize, 3, RFDETR_SIZE, RFDETR_SIZE], &input[..]))
                .map_err(|e| MlError::Runtime(format!("rfdetr input: {e}")))?;
            let out = s.run(ort::inputs![t]).map_err(|e| MlError::Runtime(format!("rfdetr: {e}")))?;
            let labels = output_f32(&out, "labels", RFDETR_QUERIES * RFDETR_CLASSES)?;
            let masks = output_f32(&out, "masks", RFDETR_QUERIES * RFDETR_MASK * RFDETR_MASK)?;
            Ok(largest_instance(labels, masks))
        })
    }

    pub(crate) fn more_faces(&self, full: RgbView<'_>, work: RgbView<'_>, yunet: &[Face]) -> Result<Option<Vec<Face>>> {
        if self.retina.is_none() {
            return Ok(None);
        }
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
        let Some(retina) = &self.retina else { return Ok(Vec::new()) };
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
        retina.with(|s| {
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

/// The int8 CLIP L/14 reads 0.92-0.97 depending on the processor's kernels; a broken model reads under 0.5.
pub fn min_correlation(id: &str) -> f32 {
    match id {
        CLIP_VISION => CLIP_INT8_MIN,
        _ => 0.99,
    }
}

const CLIP_INT8_MIN: f32 = 0.85;

fn expect_close(role: Role, got: &[f32], refs: &References) -> Result<()> {
    let id = role.id();
    let reference = refs
        .get(role.family())
        .ok_or_else(|| MlError::Runtime(format!("maximum-check.json: no reference for {}", role.family())))?;
    let c = correlation(got, reference);
    let min = min_correlation(id);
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
    ClipVision,
    Rfdetr,
    Retina,
    ClipText,
}

impl Role {
    const ALL: [Role; 5] = [Role::Dino, Role::ClipVision, Role::Rfdetr, Role::Retina, Role::ClipText];

    fn id(self) -> &'static str {
        match self {
            Role::Dino => DINO,
            Role::ClipVision => CLIP_VISION,
            Role::Rfdetr => RFDETR,
            Role::Retina => RETINA,
            Role::ClipText => CLIP_TEXT,
        }
    }

    fn of(name: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.id() == name || r.family() == name)
    }

    fn family(self) -> &'static str {
        match self {
            Role::Dino => "dinov2",
            Role::ClipVision => "clip-l14-vision",
            Role::Rfdetr => "rfdetr",
            Role::Retina => "retinaface",
            Role::ClipText => "clip-l14-text",
        }
    }

    fn output(self, s: &mut Session) -> Result<Vec<f32>> {
        match self {
            Role::Dino => {
                let image = pattern(3, DINO_SIZE, DINO_SIZE, 1.5);
                Ok(dino_raw(s, &image)?.iter().step_by(12).copied().collect())
            }
            Role::ClipVision => {
                let image = pattern(3, 224, 224, 1.5);
                let t = TensorRef::from_array_view(([1usize, 3, 224, 224], &image[..]))
                    .map_err(|e| MlError::Runtime(format!("clip-l14 input: {e}")))?;
                let out = s.run(ort::inputs![t]).map_err(|e| MlError::Runtime(format!("clip-l14: {e}")))?;
                Ok(output_f32(&out, "image_embeds", clip::L14_DIM)?[..clip::L14_DIM]
                    .iter()
                    .step_by(12)
                    .copied()
                    .collect())
            }
            Role::Rfdetr => {
                let input = pattern(3, RFDETR_SIZE, RFDETR_SIZE, 1.5);
                let t = TensorRef::from_array_view(([1usize, 3, RFDETR_SIZE, RFDETR_SIZE], &input[..]))
                    .map_err(|e| MlError::Runtime(format!("rfdetr input: {e}")))?;
                let out = s.run(ort::inputs![t]).map_err(|e| MlError::Runtime(format!("rfdetr: {e}")))?;
                let l = output_f32(&out, "labels", RFDETR_QUERIES * RFDETR_CLASSES)?;
                Ok((0..64).map(|q| l[q * RFDETR_CLASSES + COCO_PERSON]).collect())
            }
            Role::Retina => {
                let input = pattern(3, 64, 96, 50.0);
                let t = TensorRef::from_array_view(([1usize, 3, 64, 96], &input[..]))
                    .map_err(|e| MlError::Runtime(format!("retinaface input: {e}")))?;
                let out = s.run(ort::inputs![t]).map_err(|e| MlError::Runtime(format!("retinaface: {e}")))?;
                Ok(output_f32(&out, "loc", 64)?[..64].to_vec())
            }
            Role::ClipText => Err(MlError::Runtime("the text tower is checked through MaximumText".into())),
        }
    }
}

fn text_output(text: &MaximumText) -> Result<Vec<f32>> {
    let mut ids = vec![0i64; 77];
    ids[..7].copy_from_slice(&[49406, 320, 1125, 539, 320, 1929, 49407]);
    Ok(text.model.embed_ids(&ids)?.iter().step_by(12).copied().collect())
}

pub fn check_file_outputs(name: &str, path: &Path) -> Result<(&'static str, Vec<f32>)> {
    guard("check_file_outputs", || {
        let role = Role::of(name).ok_or_else(|| MlError::Runtime(format!("{name}: not a model of the pack")))?;
        let threads = default_pool_size().clamp(1, 4);
        let got = match role {
            Role::ClipText => text_output(&MaximumText::from_file(path.to_path_buf(), threads)?)?,
            _ => {
                let dims = match role {
                    Role::Dino => DINO_DIMS,
                    Role::ClipVision => CLIP_DIMS,
                    _ => &[],
                };
                let o = ModelOpts { dims, ..ModelOpts::cpu(threads) };
                let (mut s, _) = build_first("check", ModelSource::File(path.to_path_buf()), None, &o)?;
                role.output(&mut s)?
            }
        };
        Ok((role.family(), got))
    })
}

pub fn check_model_file(name: &str, path: &Path) -> Result<(f32, f32)> {
    let (family, got) = check_file_outputs(name, path)?;
    let refs = check_references()?;
    let reference = refs.get(family).ok_or_else(|| MlError::Runtime(format!("no reference for {family}")))?;
    let role = Role::of(family).ok_or_else(|| MlError::Runtime(format!("{family}: unknown")))?;
    Ok((correlation(&got, reference), min_correlation(role.id())))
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
        for f in maximum_pack_files() {
            assert!(here.contains(&f.id.as_str()), "{}", f.id);
        }
        assert!(stale_pack_files().iter().all(|f| maximum_pack_files().iter().all(|p| &p.file != f)));
        assert_eq!(stale_pack_files(), ["dinov2-base-int8.onnx"]);
    }

    #[test]
    fn roles_by_id_or_family() {
        assert_eq!(Role::of("dinov2"), Some(Role::Dino));
        assert_eq!(Role::of(DINO), Some(Role::Dino));
        assert_eq!(Role::of("clip-l14-vision-int8"), Some(Role::ClipVision));
        assert_eq!(Role::of("yunet"), None);
        assert_eq!(min_correlation(DINO), 0.99);
        assert_eq!(min_correlation(RFDETR), 0.99);
        assert_eq!(min_correlation(CLIP_VISION), 0.85);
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
