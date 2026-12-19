mod clip;
mod expression;
mod eyes;
mod faces;
mod imgproc;
mod manifest;
mod maximum;
mod onnx_patch;
mod runtime;

pub use cull_types::Precision;
pub use manifest::{arch, sha256_file};
pub use maximum::{
    check_file_outputs, check_model_file, check_references, maximum_pack_files, min_correlation, stale_pack_files,
    MaximumModels, MaximumText, PackFile, References,
};

pub use cull_types::HeadPose;
use cull_types::{FaceObservation, MlObservations, NormPoint, NormRect};
use image::RgbImage;
use imgproc::{fit_long_side, resize, RgbView};
use runtime::{build_first, compiled_accelerators, default_pool_size, ModelOpts, ModelSource, Provider, SessionPool};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const EYE_STATE_MIN_IOD_PX: f32 = eyes::MIN_IOD_PX;

pub const DETAIL_IOD_PX: f32 = 40.0;
const DETAIL_MIN_CONFIDENCE: f32 = 0.8;
const DETAIL_MIN_IOD_PX: f32 = 12.0;
const DETAIL_MAX_GAIN: f32 = 2.5;
const DETAIL_GROUP_FACES: usize = 3;
const DETAIL_GROUP_IOD_PX: f32 = 64.0;
pub const DETAIL_TARGET_IOD_PX: f32 = 64.0;

#[derive(Debug, thiserror::Error)]
pub enum MlError {
    #[error("model file missing: {0}")]
    MissingModel(String),
    #[error("model checksum mismatch for {0}")]
    Checksum(String),
    #[error("onnx runtime error: {0}")]
    Runtime(String),
    #[error("{model}: {message}")]
    Pack { model: String, message: String },
}

impl MlError {
    pub(crate) fn in_pack(self, model: &str) -> MlError {
        match self {
            MlError::Runtime(message) => MlError::Pack { model: model.to_string(), message },
            other => other,
        }
    }
}

pub type Result<T> = std::result::Result<T, MlError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Acceleration {
    #[default]
    Auto,
    CpuOnly,
    Accelerator,
}

#[derive(Debug, Clone)]
pub struct RuntimeOptions {
    pub acceleration: Acceleration,
    pub intra_threads: usize,
    pub text_search: bool,
    pub checksum_cache_dir: Option<std::path::PathBuf>,
    pub accelerator_cache_dir: Option<std::path::PathBuf>,
    pub memory_bytes: Option<u64>,
}

impl Default for RuntimeOptions {
    fn default() -> Self {
        RuntimeOptions {
            acceleration: Acceleration::Auto,
            intra_threads: 1,
            text_search: true,
            checksum_cache_dir: None,
            accelerator_cache_dir: None,
            memory_bytes: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub faces: bool,
    pub eyes: bool,
    pub embeddings: bool,
    pub aesthetic: bool,
    pub text_search: bool,
}

pub struct ModelSet {
    faces: faces::FaceDetector,
    eyes: Option<eyes::EyeModel>,
    expression: Option<expression::ExpressionModel>,
    vision: Option<clip::ClipVision>,
    text_spec: Option<(PathBuf, usize)>,
    text: Mutex<Option<Arc<clip::ClipText>>>,
    face_tags: Vec<String>,
    standard_tags: Vec<String>,
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<ModelSet>();
};

const ACCEL_POOL_SIZE: usize = 2;

fn guard<T>(what: &str, f: impl FnOnce() -> Result<T>) -> Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(_) => Err(MlError::Runtime(format!("internal error in {what}"))),
    }
}

impl ModelSet {
    pub fn load(models_dir: &Path, opts: &RuntimeOptions) -> Result<ModelSet> {
        guard("ModelSet::load", || Self::load_inner(models_dir, opts))
    }

    fn load_inner(dir: &Path, opts: &RuntimeOptions) -> Result<ModelSet> {
        manifest::set_cache_dir(opts.checksum_cache_dir.clone());
        let intra = opts.intra_threads.clamp(1, 64);
        let cpu_pool = default_pool_size();
        let mut tags: Vec<String> = Vec::new();
        let mut standard_tags: Vec<String> = Vec::new();

        for e in manifest::entries()?.iter().filter(|e| e.required) {
            if !dir.join(&e.file).is_file() {
                return Err(MlError::MissingModel(e.file.clone()));
            }
        }

        let yunet = manifest::load_verified(dir, "yunet")?.ok_or_else(|| {
            MlError::MissingModel(manifest::entry("yunet").map(|e| e.file.clone()).unwrap_or_default())
        })?;
        let patched: Arc<[u8]> = onnx_patch::make_spatial_dims_dynamic(&yunet.bytes, "input")?.into();
        let (first, spec) =
            build_first("yunet", ModelSource::Memory(patched.clone()), Some(&patched), &ModelOpts::cpu(intra))?;
        let faces = faces::FaceDetector { pool: SessionPool::new(first, spec, None, cpu_pool) };
        tags.push(yunet.entry.tag.clone());
        drop(yunet);

        let eyes = match manifest::load_verified(dir, "face-mesh")? {
            Some(m) => {
                let bytes: Arc<[u8]> = m.bytes.into();
                let (first, spec) =
                    build_first("face-mesh", ModelSource::Memory(bytes.clone()), Some(&bytes), &ModelOpts::cpu(intra))?;
                tags.push(format!("{}-{}", m.entry.tag, eyes::ALGO_TAG));
                Some(eyes::EyeModel { pool: SessionPool::new(first, spec, None, cpu_pool) })
            }
            None => {
                log::warn!("cull-ml: face mesh model missing: no eye state");
                None
            }
        };

        let expression = match (&eyes, manifest::load_verified(dir, "face-blendshapes")?) {
            (Some(_), Some(m)) => {
                let bytes: Arc<[u8]> = m.bytes.into();
                let src = ModelSource::Memory(bytes.clone());
                let (first, spec) = build_first("face-blendshapes", src, Some(&bytes), &ModelOpts::cpu(intra))?;
                tags.push(format!("{}-{}", m.entry.tag, expression::ALGO_TAG));
                Some(expression::ExpressionModel { pool: SessionPool::new(first, spec, None, cpu_pool) })
            }
            (Some(_), None) => {
                log::warn!("cull-ml: face blendshapes model missing: eye state from the eye aspect ratio");
                None
            }
            (None, _) => None,
        };

        let accels: Vec<Provider> = match opts.acceleration {
            Acceleration::CpuOnly => Vec::new(),
            Acceleration::Accelerator => compiled_accelerators(),
            Acceleration::Auto => compiled_accelerators().into_iter().filter(|p| *p != Provider::CoreMl).collect(),
        };
        let accel_cache = opts.accelerator_cache_dir.as_deref();
        let mut vision = None;
        if !accels.is_empty() {
            if let Some((entry, path)) = manifest::verify_file(dir, "clip-vision-fp16")? {
                let src = ModelSource::File(path);
                let o = ModelOpts {
                    candidates: &accels,
                    cpu_fallback: false,
                    cache_dir: accel_cache,
                    ..ModelOpts::cpu(intra)
                };
                match build_first("clip-vision-fp16", src, None, &o) {
                    Ok((first, spec)) => {
                        standard_tags.push(format!("{}-{}", entry.tag, clip::PREPROCESS_TAG));
                        vision = Some(clip::ClipVision {
                            pool: SessionPool::new(first, spec, None, ACCEL_POOL_SIZE),
                            dim: clip::EMBED_DIM,
                        });
                    }
                    Err(e) => log::warn!("cull-ml: no accelerator for CLIP ({e}), using the CPU"),
                }
            }
        }
        if vision.is_none() {
            let m = match manifest::verify_file(dir, "clip-vision")? {
                Some(m) => Some(m),
                None => manifest::verify_file(dir, "clip-vision-fp16")?,
            };
            match m {
                Some((entry, path)) => {
                    let prepacked = ort::session::builder::PrepackedWeights::new();
                    let src = ModelSource::File(path);
                    let o = ModelOpts { prepacked: Some(&prepacked), ..ModelOpts::cpu(intra) };
                    let (first, spec) = build_first("clip-vision", src, None, &o)?;
                    standard_tags.push(format!("{}-{}", entry.tag, clip::PREPROCESS_TAG));
                    vision = Some(clip::ClipVision {
                        pool: SessionPool::new(first, spec, Some(prepacked), cpu_pool),
                        dim: clip::EMBED_DIM,
                    });
                }
                None => log::warn!("cull-ml: CLIP image model missing: no embeddings, no aesthetic score"),
            }
        }
        if vision.is_some() {
            standard_tags.push("laion-linear-b32".to_string());
        }

        let mut text_spec = None;
        if opts.text_search {
            if let Some((_, path)) = manifest::verify_file(dir, "clip-text")? {
                let threads = intra.max(default_pool_size().min(4));
                text_spec = Some((path, threads));
            } else {
                log::warn!("cull-ml: CLIP text model missing: no text search");
            }
        }

        Ok(ModelSet {
            faces,
            eyes,
            expression,
            vision,
            text_spec,
            text: Mutex::new(None),
            face_tags: tags,
            standard_tags,
        })
    }

    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            faces: true,
            eyes: self.eyes.is_some(),
            embeddings: self.vision.is_some(),
            aesthetic: self.vision.is_some(),
            text_search: self.text_spec.is_some(),
        }
    }

    pub fn prepare(&self, workers: usize) {
        self.prepare_for(workers, Precision::Standard)
    }

    pub fn prepare_for(&self, workers: usize, precision: Precision) {
        let workers = workers.max(1);
        std::thread::scope(|s| {
            s.spawn(|| self.faces.pool.warm(workers));
            if let Some(e) = &self.eyes {
                s.spawn(|| e.pool.warm(workers));
            }
            if let Some(x) = &self.expression {
                s.spawn(|| x.pool.warm(workers));
            }
            if let (Some(v), Precision::Standard) = (&self.vision, precision) {
                s.spawn(|| v.pool.warm(workers));
            }
        });
    }

    pub fn accelerator(&self) -> String {
        self.vision.as_ref().map(|v| v.pool.provider()).unwrap_or(Provider::Cpu).name().to_string()
    }

    pub fn analyze(&self, img: &RgbImage) -> Result<MlObservations> {
        guard("analyze", || self.analyze_inner(img, &|_| None, None))
    }

    pub fn analyze_with_detail<'d>(
        &self,
        img: &RgbImage,
        detail: &dyn Fn(u32) -> Option<&'d RgbImage>,
    ) -> Result<MlObservations> {
        guard("analyze", || self.analyze_inner(img, detail, None))
    }

    pub fn analyze_maximum<'d>(
        &self,
        max: &MaximumModels,
        img: &RgbImage,
        detail: &dyn Fn(u32) -> Option<&'d RgbImage>,
    ) -> Result<MlObservations> {
        guard("analyze", || self.analyze_inner(img, detail, Some(max)))
    }

    fn analyze_inner<'d>(
        &self,
        img: &RgbImage,
        detail: &dyn Fn(u32) -> Option<&'d RgbImage>,
        max: Option<&MaximumModels>,
    ) -> Result<MlObservations> {
        let models = match max {
            Some(m) => self.models_id_maximum(m),
            None => self.models_id(),
        };
        let mut obs = MlObservations { models, ..Default::default() };
        let Some(full) = RgbView::new(img.width(), img.height(), img.as_raw()) else {
            return Ok(obs);
        };
        let (ww, wh) = fit_long_side(full.w, full.h, faces::FINE_LONG);
        let work_buf;
        let work = if (ww, wh) == (full.w, full.h) {
            full
        } else {
            use fast_image_resize::{FilterType, ResizeAlg};
            work_buf = resize(full, ww, wh, ResizeAlg::Convolution(FilterType::Box))?;
            work_buf.view()
        };

        let mut detected = self.faces.detect(full, work)?;
        if let Some(m) = max {
            let t = std::time::Instant::now();
            let more = m.more_faces(full, work, &detected)?;
            if more.is_some() {
                log::trace!("cull-ml: retinaface {:?}", t.elapsed());
            }
            if let Some(more) = more {
                detected.extend(more);
                detected.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
            }
        }
        let mut readings = match &self.eyes {
            Some(e) if !detected.is_empty() => {
                let wanted = detail_long_edge(&detected, full.w.max(full.h));
                let fine = wanted.and_then(detail).and_then(|d| detail_view(d, full));
                let (src, scale) = fine.unwrap_or((full, 1.0));
                e.read(src, scale, work, work.w as f32 / full.w as f32, &detected)?
            }
            _ => vec![None; detected.len()],
        };
        if let Some(x) = &self.expression {
            self.read_expressions(x, &mut readings)?;
        }
        let (fw, fh) = (full.w as f32, full.h as f32);
        let norm = |p: [f32; 2]| NormPoint { x: (p[0] / fw).clamp(0.0, 1.0), y: (p[1] / fh).clamp(0.0, 1.0) };
        obs.faces = detected
            .iter()
            .zip(readings)
            .map(|(f, reading)| {
                let r = reading.as_ref();
                let x0 = (f.x / fw).clamp(0.0, 1.0);
                let y0 = (f.y / fh).clamp(0.0, 1.0);
                let x1 = ((f.x + f.w) / fw).clamp(0.0, 1.0);
                let y1 = ((f.y + f.h) / fh).clamp(0.0, 1.0);
                let bbox = NormRect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
                FaceObservation {
                    bbox,
                    confidence: f.score.clamp(0.0, 1.0),
                    landmarks: f.kps.map(norm),
                    right_eye_open: r.and_then(|r| r.right_open),
                    left_eye_open: r.and_then(|r| r.left_open),
                    expression: r.and_then(|r| r.expression),
                    sharpness: None,
                    area_ratio: bbox.w * bbox.h,
                    mesh_presence: r.map(|r| r.presence),
                    pose: r.and_then(|r| r.pose),
                    skin_luma: None,
                    skin_clipped: None,
                }
            })
            .collect();

        match max {
            Some(m) => {
                let t = std::time::Instant::now();
                obs.embedding = Some(m.dino_embed(work)?);
                let t_dino = t.elapsed();
                let (e, a) = m.clip_embed(work)?;
                let t_clip = t.elapsed() - t_dino;
                obs.search_embedding = Some(e);
                obs.aesthetic = a;
                if !obs.faces.iter().any(usable_face) {
                    obs.subject = m.subject(work)?;
                }
                log::trace!(
                    "cull-ml: dinov2 {t_dino:?} clip-l14 {t_clip:?} rfdetr {:?}",
                    t.elapsed() - t_dino - t_clip
                );
            }
            None => {
                if let Some(v) = &self.vision {
                    let e = v.embed(work)?;
                    obs.aesthetic = clip::aesthetic(&e);
                    obs.embedding = Some(e);
                }
            }
        }
        Ok(obs)
    }

    fn read_expressions(
        &self,
        x: &expression::ExpressionModel,
        readings: &mut [Option<eyes::MeshReading>],
    ) -> Result<()> {
        let idx: Vec<usize> = (0..readings.len())
            .filter(|&i| readings[i].as_ref().is_some_and(|r| r.pose.is_some() && !r.landmarks.is_empty()))
            .collect();
        let meshes: Vec<&[f32]> =
            idx.iter().filter_map(|&i| readings[i].as_ref().map(|r| r.landmarks.as_slice())).collect();
        let scores = x.run(&meshes)?;
        for (&i, s) in idx.iter().zip(scores) {
            let (Some(r), Some(s)) = (readings[i].as_mut(), s) else { continue };
            let Some(e) = expression::expression_of(&s) else { continue };
            let ear = [r.right_ear.map(eyes::open_logit), r.left_ear.map(eyes::open_logit)];
            let [right, left] = expression::open_probability(&e, ear);
            r.right_open = right.or(r.right_open);
            r.left_open = left.or(r.left_open);
            r.expression = Some(e);
        }
        Ok(())
    }

    pub fn embed_text(&self, text: &str) -> Result<Vec<f32>> {
        let Some((path, threads)) = &self.text_spec else {
            return Err(MlError::MissingModel(
                manifest::entry("clip-text").map(|e| e.file.clone()).unwrap_or_else(|_| "clip text model".into()),
            ));
        };
        let clip_text = {
            let mut slot = self.text.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(existing) = slot.as_ref() {
                existing.clone()
            } else {
                let src = ModelSource::File(path.clone());
                let (session, _) = build_first("clip-text", src, None, &ModelOpts::cpu(*threads))?;
                let built = Arc::new(clip::ClipText {
                    session: Mutex::new(session),
                    tokenizer: instant_clip_tokenizer::Tokenizer::new(),
                    dim: clip::EMBED_DIM,
                });
                *slot = Some(built.clone());
                built
            }
        };
        guard("embed_text", || clip_text.embed(text))
    }

    pub fn models_id(&self) -> String {
        self.face_tags.iter().chain(&self.standard_tags).cloned().collect::<Vec<_>>().join("+")
    }

    pub fn models_id_maximum(&self, max: &MaximumModels) -> String {
        self.face_tags.iter().chain(max.tags()).cloned().collect::<Vec<_>>().join("+")
    }
}

pub fn is_maximum_models_id(models_id: &str) -> bool {
    models_id.split('+').any(|t| t.starts_with("clip-l14"))
}

fn usable_face(f: &FaceObservation) -> bool {
    f.confidence >= 0.8 && f.mesh_presence.is_none_or(|p| p >= eyes::MIN_PRESENCE) && f.area_ratio >= 0.0015
}

fn detail_long_edge(faces: &[faces::Face], long: u32) -> Option<u32> {
    let to_1440 = 1440.0 / long.max(1) as f32;
    let confident = || faces.iter().take(eyes::MAX_FACES).filter(|f| f.score >= DETAIL_MIN_CONFIDENCE);
    let small: Vec<f32> =
        confident().map(|f| f.iod()).filter(|&d| (DETAIL_MIN_IOD_PX..DETAIL_IOD_PX).contains(&(d * to_1440))).collect();
    let group: Vec<f32> = confident().map(|f| f.iod()).filter(|&d| d * to_1440 < DETAIL_GROUP_IOD_PX).collect();
    let needing = if !small.is_empty() {
        small
    } else if group.len() >= DETAIL_GROUP_FACES {
        group
    } else {
        return None;
    };
    let smallest = needing.into_iter().fold(f32::INFINITY, f32::min).max(1.0);
    let gain = (DETAIL_TARGET_IOD_PX / smallest).clamp(1.25, DETAIL_MAX_GAIN);
    Some((long as f32 * gain).round() as u32)
}

fn detail_view<'d>(detail: &'d RgbImage, full: RgbView<'_>) -> Option<(RgbView<'d>, f32)> {
    let v = RgbView::new(detail.width(), detail.height(), detail.as_raw())?;
    let scale = v.w as f32 / full.w as f32;
    let same_shape = ((v.h as f32 / full.h as f32) / scale - 1.0).abs() < 0.01;
    (same_shape && scale > 1.05).then_some((v, scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(score: f32, iod: f32) -> faces::Face {
        faces::Face {
            score,
            x: 0.0,
            y: 0.0,
            w: 2.5 * iod,
            h: 3.0 * iod,
            kps: [[0.0, 0.0], [iod, 0.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        }
    }

    #[test]
    fn detail_is_asked_for_small_confident_faces_and_groups() {
        assert_eq!(detail_long_edge(&[face(0.9, 32.0)], 1620), Some(3240));
        assert_eq!(detail_long_edge(&[face(0.9, 80.0)], 1620), None, "a portrait reads fine");
        assert_eq!(detail_long_edge(&[face(0.75, 30.0)], 1620), None, "not a subject: no decode");
        assert_eq!(detail_long_edge(&[face(0.9, 8.0)], 1620), None, "a figure in the background");
        let group = [face(0.9, 55.0), face(0.9, 55.0), face(0.85, 50.0)];
        assert_eq!(detail_long_edge(&group, 1620), Some(2074), "group: at least 1.25x");
        assert_eq!(detail_long_edge(&[face(0.9, 15.0)], 1620), Some(4050), "capped at 2.5x");
        assert_eq!(detail_long_edge(&[], 1620), None);
    }

    #[test]
    fn detail_must_be_the_same_picture_and_larger() {
        let full = RgbImage::new(160, 100);
        let fv = RgbView::new(160, 100, full.as_raw()).unwrap();
        let big = RgbImage::new(640, 400);
        assert_eq!(detail_view(&big, fv).map(|(v, s)| (v.w, s)), Some((640, 4.0)));
        assert!(detail_view(&RgbImage::new(640, 480), fv).is_none(), "other aspect ratio");
        assert!(detail_view(&RgbImage::new(160, 100), fv).is_none(), "not larger");
    }
}
