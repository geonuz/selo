mod exposure;
mod group;
mod hash;
mod prep;
mod score;
mod sharpness;
mod xmp;

use cull_types::{
    Assessment, ColorLabel, CullSettings, ExifInfo, ExposureMetrics, FaceObservation, Flag, ImageHashes, LabelLanguage,
    NormRect, Scene, SharpnessMetrics, SimilarGroup, SubjectObservation, TechnicalMetrics,
};
use image::RgbImage;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum AnalysisError {
    #[error("i/o error on {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid xmp in {path}: {reason}")]
    InvalidXmp { path: String, reason: String },
}

pub type Result<T> = std::result::Result<T, AnalysisError>;

pub const WORKING_LONG_EDGE: u32 = prep::WORK_LONG_EDGE as u32;

pub const MIN_REGION_PX: u32 = 32;

pub const MAX_REGION_PX: u32 = 640;

pub const UNKNOWN_FOCUS: f32 = sharpness::UNKNOWN_FOCUS;

pub fn compute_metrics(img: &RgbImage) -> TechnicalMetrics {
    let g = prep::luma_fit(img, prep::WORK_LONG_EDGE);
    if g.is_empty() {
        return TechnicalMetrics::default();
    }
    let f = sharpness::frame_focus(&g);
    let e = exposure::exposure(&g);
    TechnicalMetrics {
        sharpness: SharpnessMetrics {
            global: f.global_energy,
            peak: f.peak_energy,
            subject: None,
            motion_blur: f.motion,
            score: f.score,
        },
        exposure: ExposureMetrics {
            mean_luma: e.mean,
            median_luma: e.median,
            highlights_clipped: e.clip_hi,
            shadows_clipped: e.clip_lo,
            contrast: e.contrast,
            score: e.score,
        },
        hashes: ImageHashes { phash: hash::phash(&g), dhash: hash::dhash(&g) },
    }
}

pub fn region_sharpness(img: &RgbImage, region: NormRect) -> f32 {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let r = region;
    if w < 1.0 || h < 1.0 || ![r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite()) {
        return UNKNOWN_FOCUS;
    }
    let (ax, bx) = (r.x.min(r.x + r.w), r.x.max(r.x + r.w));
    let (ay, by) = (r.y.min(r.y + r.h), r.y.max(r.y + r.h));
    let (cx, cy) = ((ax + bx) * 0.5, (ay + by) * 0.5);
    if !(0.0..=1.0).contains(&cx) || !(0.0..=1.0).contains(&cy) {
        return UNKNOWN_FOCUS;
    }
    let span = |a: f32, b: f32, size: f32, min_px: f32| -> (usize, usize) {
        let min = min_px.min(size);
        let (mut lo, mut hi) = ((a * size).floor().max(0.0), (b * size).ceil().min(size));
        if hi - lo < min {
            let c = ((a + b) * 0.5 * size).clamp(0.0, size);
            lo = (c - min * 0.5).round().clamp(0.0, size - min);
            hi = lo + min;
        }
        (lo as usize, hi as usize)
    };
    let (x0, x1) = span(ax, bx, w, MIN_REGION_PX as f32);
    let (y0, y1) = span(ay, by, h, MIN_REGION_PX as f32);
    let g = prep::luma_rect(img, x0, y0, x1, y1, MAX_REGION_PX as usize);
    let (score, _, edges) = sharpness::region_focus(&g, None);
    if edges >= REGION_RETRY_EDGES || (x1 - x0).max(y1 - y0) >= REGION_CONTEXT_BELOW_PX {
        return score;
    }
    let side = ((x1 - x0).max(y1 - y0) as f32 * 3.0).max(REGION_CONTEXT_BELOW_PX as f32);
    let (cx, cy) = ((x0 + x1) as f32 * 0.5 / w, (y0 + y1) as f32 * 0.5 / h);
    let (hx, hy) = (side * 0.5 / w, side * 0.5 / h);
    let (cx0, cx1) = span(cx - hx, cx + hx, w, side);
    let (cy0, cy1) = span(cy - hy, cy + hy, h, side);
    match sharpness::estimate_noise(&prep::luma_rect(img, cx0, cy0, cx1, cy1, usize::MAX)) {
        Some(noise) => sharpness::region_focus(&g, Some(noise)).0,
        None => score,
    }
}

const REGION_RETRY_EDGES: u32 = 25;
const REGION_CONTEXT_BELOW_PX: usize = 128;

pub const EYE_FOCUS_IOD_PX: f32 = 64.0;
const EYE_PATCH_W: f32 = 1.0;
const EYE_PATCH_H: f32 = 0.55;
const EYE_CONTEXT_W: f32 = 2.4;
const EYE_CONTEXT_H: f32 = 1.6;
const EYE_MIN_EDGES: u32 = 12;
const EYE_MIN_IOD_PX: f32 = 8.0;

fn px_box(img: &RgbImage, cx: f32, cy: f32, w: f32, h: f32) -> Option<(usize, usize, usize, usize)> {
    let (iw, ih) = (img.width() as f32, img.height() as f32);
    if ![cx, cy, w, h].iter().all(|v| v.is_finite()) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let x0 = (cx - w / 2.0).floor().clamp(0.0, iw);
    let x1 = (cx + w / 2.0).ceil().clamp(0.0, iw);
    let y0 = (cy - h / 2.0).floor().clamp(0.0, ih);
    let y1 = (cy + h / 2.0).ceil().clamp(0.0, ih);
    (x1 - x0 >= 2.0 && y1 - y0 >= 2.0).then_some((x0 as usize, y0 as usize, x1 as usize, y1 as usize))
}

fn eyes_px(img: &RgbImage, face: &FaceObservation) -> Option<([f32; 2], [f32; 2], f32)> {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let [r, l] = [face.landmarks[0], face.landmarks[1]];
    let (r, l) = ([r.x * w, r.y * h], [l.x * w, l.y * h]);
    let iod = ((l[0] - r[0]).powi(2) + (l[1] - r[1]).powi(2)).sqrt();
    (iod.is_finite() && iod >= EYE_MIN_IOD_PX).then_some((r, l, iod))
}

fn eye_regions(img: &RgbImage, face: &FaceObservation) -> Option<(Option<prep::Gray>, prep::Gray)> {
    let (r, l, iod) = eyes_px(img, face)?;
    let scale = (EYE_FOCUS_IOD_PX / iod).min(1.0);
    let at = |(x0, y0, x1, y1): (usize, usize, usize, usize)| {
        let long = ((x1 - x0).max(y1 - y0) as f32 * scale).round().max(8.0) as usize;
        prep::luma_rect(img, x0, y0, x1, y1, long)
    };
    let (mx, my) = ((r[0] + l[0]) / 2.0, (r[1] + l[1]) / 2.0);
    let context = at(px_box(img, mx, my, EYE_CONTEXT_W * iod, EYE_CONTEXT_H * iod)?);
    let (bw, bh) = ((l[0] - r[0]).abs() + EYE_PATCH_W * iod, (l[1] - r[1]).abs() + EYE_PATCH_H * iod);
    let band = px_box(img, mx, my, bw, bh).map(at);
    Some((band, context))
}

pub fn eye_sharpness(img: &RgbImage, face: &FaceObservation) -> Option<f32> {
    let (band, context) = eye_regions(img, face)?;
    let noise = sharpness::estimate_noise(&context);
    if let Some(band) = band {
        let (score, _, edges) = sharpness::region_focus(&band, noise);
        if edges >= EYE_MIN_EDGES {
            return Some(score);
        }
    }
    let (score, _, edges) = sharpness::region_focus(&context, noise);
    (edges > 0).then_some(score)
}

fn skin_box(img: &RgbImage, face: &FaceObservation) -> Option<(usize, usize, usize, usize)> {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let b = face.bbox;
    px_box(img, (b.x + b.w * 0.5) * w, (b.y + b.h * 0.55) * h, b.w * 0.6 * w, b.h * 0.6 * h)
}

const SKIN_PERCENTILE: f32 = 0.65;

pub fn skin_exposure(img: &RgbImage, face: &FaceObservation) -> Option<(f32, f32)> {
    let (x0, y0, x1, y1) = skin_box(img, face)?;
    let g = prep::luma_rect(img, x0, y0, x1, y1, 96);
    if g.px.len() < 16 {
        return None;
    }
    let mut v = g.px.clone();
    v.sort_by(|a, b| a.total_cmp(b));
    let median = v[((v.len() - 1) as f32 * SKIN_PERCENTILE).round() as usize] / 255.0;
    let clipped = v.iter().filter(|&&p| p >= 250.0).count() as f32 / v.len() as f32;
    Some((median.clamp(0.0, 1.0), clipped))
}

const SUBJECT_GRID: usize = 256;

pub fn subject_measures(img: &RgbImage, subject: &SubjectObservation) -> (Option<f32>, Option<f32>) {
    let focus = Some(region_sharpness(img, subject.bbox)).filter(|&f| f != UNKNOWN_FOCUS);
    let Some(mask) = subject.mask.as_ref() else { return (focus, None) };
    let g = prep::luma_rect(img, 0, 0, img.width() as usize, img.height() as usize, SUBJECT_GRID);
    if g.is_empty() {
        return (focus, None);
    }
    let px: Vec<f32> = (0..g.h)
        .flat_map(|y| (0..g.w).map(move |x| (x, y)))
        .filter(|&(x, y)| mask.contains((x as f32 + 0.5) / g.w as f32, (y as f32 + 0.5) / g.h as f32))
        .map(|(x, y)| g.px[y * g.w + x])
        .collect();
    if px.len() < 64 {
        return (focus, None);
    }
    let stats = exposure::exposure(&prep::Gray { w: px.len(), h: 1, px });
    (focus, Some(stats.ev_over))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmbeddingSpace {
    #[default]
    ClipB32,
    DinoV2,
}

#[derive(Debug, Clone)]
pub struct PhotoFacts<'a> {
    pub id: &'a str,
    pub exif: &'a ExifInfo,
    pub metrics: &'a TechnicalMetrics,
    pub faces: &'a [FaceObservation],
    pub embedding: Option<&'a [f32]>,
    pub embedding_space: EmbeddingSpace,
    pub aesthetic: Option<f32>,
    pub subject: Option<&'a SubjectObservation>,
}

pub fn group_setups(photos: &[PhotoFacts<'_>], settings: &CullSettings) -> Vec<SimilarGroup> {
    group::group_setups(photos, settings)
}

pub fn split_scenes(photos: &[PhotoFacts<'_>], settings: &CullSettings) -> Vec<Scene> {
    group::split_scenes(photos, settings)
}

pub fn split_scenes_visual(photos: &[PhotoFacts<'_>], settings: &CullSettings) -> Vec<Scene> {
    group::split_scenes_visual(photos, settings)
}

pub fn assess_with_target(
    photos: &[PhotoFacts<'_>],
    groups: &[SimilarGroup],
    scenes: &[Scene],
    settings: &CullSettings,
    target_count: Option<u32>,
) -> Vec<Assessment> {
    score::assess_with_target(photos, groups, scenes, settings, target_count)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmpSource {
    Photographer,
    Decision,
}

#[derive(Debug, Clone)]
pub struct XmpPayload {
    pub rating: i8,
    pub rating_source: XmpSource,
    pub label: ColorLabel,
    pub label_source: XmpSource,
    pub label_language: LabelLanguage,
    pub flag: Flag,
    pub flag_source: XmpSource,
    pub assessment: Option<Assessment>,
}

pub fn write_xmp_sidecar(photo_path: &Path, payload: &XmpPayload) -> Result<std::path::PathBuf> {
    xmp::write_sidecar(photo_path, payload)
}

#[doc(hidden)]
pub mod internals {
    use super::*;

    #[derive(Debug, Clone, Copy, Default)]
    pub struct FocusDebug {
        pub work_w: usize,
        pub work_h: usize,
        pub peak_width: Option<f32>,
        pub global_width: Option<f32>,
        pub edges: u32,
        pub confidence: f32,
        pub score: f32,
        pub motion_ratio: f32,
        pub motion: f32,
        pub noise_sigma: f32,
        pub noise_blur_grad: f32,
        pub vol_global: f32,
        pub vol_peak: f32,
        pub tenengrad_peak: f32,
        pub modlap_peak: f32,
    }

    fn p90(mut v: Vec<f32>) -> f32 {
        if v.is_empty() {
            return 0.0;
        }
        v.sort_by(|a, b| a.total_cmp(b));
        v[((v.len() - 1) as f32 * 0.9).round() as usize]
    }

    pub fn focus_debug(img: &RgbImage) -> FocusDebug {
        let g = prep::luma_fit(img, prep::WORK_LONG_EDGE);
        let (nx, ny) = sharpness::grid_for(g.w, g.h);
        let Some(a) = sharpness::analyze(&g, nx, ny, true) else {
            return FocusDebug { work_w: g.w, work_h: g.h, ..Default::default() };
        };
        let f = sharpness::frame_focus_from(&a);
        let nt = a.nx * a.ny;
        let noise_blur_grad = a.noise_blur_grad;
        let noise = 2.0 * a.noise_grad * a.noise_grad;
        let ten: Vec<f32> = (0..nt)
            .map(|t| {
                let px = a.tile_px[t].max(1) as f64;
                ((a.tile_ten[t] / px) as f32 - noise).max(0.0)
            })
            .collect();
        let ml: Vec<f32> = (0..nt).map(|t| (a.tile_modlap[t] / a.tile_px[t].max(1) as f64) as f32).collect();
        FocusDebug {
            work_w: g.w,
            work_h: g.h,
            peak_width: f.peak_width,
            global_width: f.global_width,
            edges: f.edges,
            confidence: f.confidence,
            score: f.score,
            motion_ratio: f.motion_ratio,
            motion: f.motion,
            noise_sigma: f.noise_sigma,
            noise_blur_grad,
            vol_global: f.global_energy,
            vol_peak: f.peak_energy,
            tenengrad_peak: p90(ten),
            modlap_peak: p90(ml),
        }
    }

    #[derive(Debug, Clone, Copy, Default)]
    pub struct ExposureDebug {
        pub median: f32,
        pub p02: f32,
        pub p98: f32,
        pub p999: f32,
        pub clip_hi: f32,
        pub clip_lo: f32,
        pub ev_under: f32,
        pub ev_over: f32,
        pub score: f32,
    }

    pub fn exposure_debug(img: &RgbImage) -> ExposureDebug {
        let g = prep::luma_fit(img, prep::WORK_LONG_EDGE);
        let e = exposure::exposure(&g);
        ExposureDebug {
            median: e.median,
            p02: e.p02,
            p98: e.p98,
            p999: e.p999,
            clip_hi: e.clip_hi,
            clip_lo: e.clip_lo,
            ev_under: e.ev_under,
            ev_over: e.ev_over,
            score: e.score,
        }
    }

    pub fn stage_timings(img: &RgbImage) -> Vec<(&'static str, f64)> {
        use std::time::Instant;
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let mut out = Vec::new();
        let t = Instant::now();
        let g = prep::luma_fit(img, prep::WORK_LONG_EDGE);
        out.push(("luma + resize", ms(t)));
        let t = Instant::now();
        let (nx, ny) = sharpness::grid_for(g.w, g.h);
        let a = sharpness::analyze(&g, nx, ny, false);
        out.push(("edge analysis", ms(t)));
        let t = Instant::now();
        if let Some(a) = &a {
            std::hint::black_box(sharpness::frame_focus_from(a));
        }
        out.push(("focus aggregation", ms(t)));
        let t = Instant::now();
        std::hint::black_box(exposure::exposure(&g));
        out.push(("exposure", ms(t)));
        let t = Instant::now();
        std::hint::black_box((hash::phash(&g), hash::dhash(&g)));
        out.push(("hashes", ms(t)));
        out
    }

    pub fn region_debug(img: &RgbImage, region: NormRect) -> (f32, Option<f32>, u32) {
        let (w, h) = (img.width() as f32, img.height() as f32);
        let x0 = ((region.x * w).max(0.0)) as usize;
        let y0 = ((region.y * h).max(0.0)) as usize;
        let x1 = (((region.x + region.w) * w).min(w)) as usize;
        let y1 = (((region.y + region.h) * h).min(h)) as usize;
        let g = prep::luma_rect(img, x0, y0, x1, y1, MAX_REGION_PX as usize);
        sharpness::region_focus(&g, None)
    }

    pub fn eye_debug(img: &RgbImage, face: &FaceObservation) -> Vec<(f32, Option<f32>, u32)> {
        let Some((band, context)) = eye_regions(img, face) else { return Vec::new() };
        let noise = sharpness::estimate_noise(&context);
        band.iter().chain(std::iter::once(&context)).map(|g| sharpness::region_focus(g, noise)).collect()
    }

    pub fn width_to_score(width: f32) -> f32 {
        sharpness::width_to_score(width)
    }

    pub fn hamming(a: u64, b: u64) -> u32 {
        hash::hamming(a, b)
    }

    pub fn xmp_properties(xmp: &[u8]) -> std::result::Result<Vec<(String, String, String)>, String> {
        xmp::read_props(xmp)
    }

    pub fn xmp_sidecar_path(photo: &Path) -> Option<std::path::PathBuf> {
        xmp::sidecar_path(photo)
    }
}
