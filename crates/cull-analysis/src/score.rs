use crate::exposure;
use crate::hash::{exact_copy_sets, CopyKey};
use crate::{EmbeddingSpace, PhotoFacts};
use cull_types::{
    Assessment, CullSettings, FaceObservation, GroupKind, Reason, Scene, ScoreBreakdown, Sensitivity, SimilarGroup,
    Verdict,
};
use std::collections::HashMap;

const FACE_MIN_CONFIDENCE: f32 = 0.5;
pub(crate) const MAIN_FACE_CONFIDENCE: f32 = 0.8;
pub(crate) const MESH_PRESENCE: f32 = 0.5;
pub(crate) const MAIN_FACE_MIN_AREA: f32 = 0.0015;
const FACE_RELIABLE_AREA: f32 = 0.005;
const SUBJECT_BLOCK_AREA: f32 = 0.012;
const SUBJECT_SHARP_FACE: f32 = 0.75;
const SUBJECT_SHARP_UNDER_MOTION: f32 = 0.9;
const HEAD_AWAY_YAW: f32 = 50.0;
const HEAD_AWAY_PITCH: f32 = 25.0;
const HEAD_AWAY_ROLL: f32 = 35.0;
const COMPARABLE_FACE_RATIO: f32 = 0.25;
const EYES_MIN_AREA: f32 = 0.003;
const SKIN_MESH_PRESENCE: f32 = 0.9;
const SUBJECT_MIN_AREA: f32 = 0.01;
const GROUP_PHOTO_MIN_FACES: usize = 3;
const EYES_SCORE_CLOSED: f32 = 0.35;
const EYES_SOFT_MARGIN: f32 = 0.15;

const W_FOCUS: f32 = 0.50;
const W_EXPOSURE: f32 = 0.20;
const W_EYES: f32 = 0.15;
const W_SMILE: f32 = 0.08;
const W_UNIQUENESS: f32 = 0.05;
const GROUP_ALTERNATE_MAX: usize = 2;
const GROUP_ALTERNATE_MARGIN: f32 = 6.0;
const AESTHETIC_SHARE: f32 = 0.10;
const FACE_FOCUS_WEIGHT: f32 = 0.6;
const MOTION_FOCUS_PENALTY: f32 = 0.5;
const GATE_BELOW: f32 = 0.5;
const GATE_FLOOR: f32 = 0.6;

const REF_PERCENTILE: f32 = 0.75;
const REF_PRIOR_WEIGHT: f32 = 12.0;
const FOCUS_REF_PRIOR: f32 = 0.85;
const FACE_REF_PRIOR: f32 = 0.85;
const EXPOSURE_REF_PRIOR: f32 = 0.90;

const AES_SPREAD_MIN: f32 = 0.35;
const AES_SLOPE: f32 = 1.3;
const AES_ABS_CENTER: f32 = 5.0;
const AES_ABS_SPREAD: f32 = 0.9;
const AES_PRIOR_WEIGHT: f32 = 8.0;

#[derive(Debug, Clone, Copy)]
struct Rule {
    obvious: f32,
    abs: f32,
    rel: f32,
    soft_abs: f32,
    soft_rel: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    None,
    Soft,
    Block,
    Obvious,
}

impl Rule {
    fn level(&self, q: f32, reference: f32) -> Level {
        if q < self.obvious {
            Level::Obvious
        } else if q < self.abs && q < self.rel * reference {
            Level::Block
        } else if q < self.soft_abs && q < self.soft_rel * reference {
            Level::Soft
        } else {
            Level::None
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Params {
    focus: Rule,
    face: Rule,
    exposure: Rule,
    motion_soft: f32,
    motion_block: f32,
    motion_obvious: f32,
    eyes_closed_below: f32,
    eyes_group_soft: f32,
    eyes_group_block: f32,
    eyes_can_reject: bool,
    eyes_on_portraits: bool,
    group_margin: f32,
}

impl Params {
    fn new(s: Sensitivity) -> Params {
        match s {
            Sensitivity::Strict => Params {
                focus: Rule { obvious: 0.20, abs: 0.50, rel: 0.75, soft_abs: 0.70, soft_rel: 0.88 },
                face: Rule { obvious: 0.15, abs: 0.40, rel: 0.70, soft_abs: 0.55, soft_rel: 0.85 },
                exposure: Rule { obvious: 0.15, abs: 0.40, rel: 0.65, soft_abs: 0.65, soft_rel: 0.80 },
                motion_soft: 0.30,
                motion_block: 0.50,
                motion_obvious: 0.85,
                eyes_closed_below: 0.50,
                eyes_group_soft: 1e-6,
                eyes_group_block: 0.15,
                eyes_can_reject: true,
                eyes_on_portraits: true,
                group_margin: 2.0,
            },
            Sensitivity::Balanced => Params {
                focus: Rule { obvious: 0.12, abs: 0.30, rel: 0.60, soft_abs: 0.50, soft_rel: 0.80 },
                face: Rule { obvious: 0.08, abs: 0.28, rel: 0.55, soft_abs: 0.42, soft_rel: 0.72 },
                exposure: Rule { obvious: 0.06, abs: 0.25, rel: 0.50, soft_abs: 0.50, soft_rel: 0.70 },
                motion_soft: 0.40,
                motion_block: 0.65,
                motion_obvious: 0.90,
                eyes_closed_below: 0.35,
                eyes_group_soft: 0.15,
                eyes_group_block: 0.30,
                eyes_can_reject: false,
                eyes_on_portraits: false,
                group_margin: 4.0,
            },
            Sensitivity::Lenient => Params {
                focus: Rule { obvious: 0.05, abs: 0.12, rel: 0.40, soft_abs: 0.25, soft_rel: 0.55 },
                face: Rule { obvious: 0.03, abs: 0.12, rel: 0.35, soft_abs: 0.22, soft_rel: 0.50 },
                exposure: Rule { obvious: 0.02, abs: 0.08, rel: 0.30, soft_abs: 0.25, soft_rel: 0.50 },
                motion_soft: 0.60,
                motion_block: 0.85,
                motion_obvious: 0.97,
                eyes_closed_below: 0.20,
                eyes_group_soft: 0.30,
                eyes_group_block: 0.50,
                eyes_can_reject: false,
                eyes_on_portraits: false,
                group_margin: 7.0,
            },
        }
    }
}

fn finite_or(v: f32, default: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        default
    }
}

fn unit(v: f32, default: f32) -> f32 {
    finite_or(v, default).clamp(0.0, 1.0)
}

fn clean(v: Option<f32>) -> Option<f32> {
    v.filter(|x| x.is_finite()).map(|x| x.clamp(0.0, 1.0))
}

const TURNED_HEAD_YAW: f32 = 25.0;
const LOOKING_DOWN_PITCH: f32 = 15.0;

pub(crate) fn openness(f: &FaceObservation) -> Option<f32> {
    let (r, l) = (clean(f.right_eye_open), clean(f.left_eye_open));
    let turned = f.pose.is_some_and(|p| {
        (p.yaw.is_finite() && p.yaw.abs() >= TURNED_HEAD_YAW) || (p.pitch.is_finite() && p.pitch >= LOOKING_DOWN_PITCH)
    });
    match (r, l) {
        (Some(r), Some(l)) if turned => Some(r.max(l)),
        (Some(r), Some(l)) => Some(r.min(l)),
        (Some(v), None) | (None, Some(v)) => Some(v),
        (None, None) => None,
    }
}

pub(crate) fn mesh_ran(photos: &[PhotoFacts<'_>]) -> bool {
    photos.iter().any(|p| p.faces.iter().any(|f| f.mesh_presence.is_some()))
}

fn is_subject(f: &FaceObservation, mesh: bool) -> bool {
    usable(f)
        && f.confidence >= MAIN_FACE_CONFIDENCE
        && match f.mesh_presence {
            Some(p) => p.is_finite() && p >= MESH_PRESENCE,
            None => !mesh,
        }
}

fn usable(f: &FaceObservation) -> bool {
    f.confidence.is_finite() && f.confidence >= FACE_MIN_CONFIDENCE && f.area_ratio.is_finite() && f.area_ratio > 0.0
}

pub(crate) fn main_face(faces: &[FaceObservation], mesh: bool) -> Option<&FaceObservation> {
    faces
        .iter()
        .filter(|f| is_subject(f, mesh))
        .max_by(|a, b| a.area_ratio.total_cmp(&b.area_ratio))
        .filter(|f| f.area_ratio >= MAIN_FACE_MIN_AREA)
}

#[derive(Debug, Clone)]
struct Features {
    frame_focus: f32,
    motion: f32,
    face_area: f32,
    face_focus: Option<f32>,
    other_face_sharp: bool,
    head_away: bool,
    subject_focus: Option<f32>,
    main_open: Option<f32>,
    group_open: Vec<f32>,
    smile: Option<f32>,
    exposure: f32,
    bright: bool,
    frame_exposure: Option<f32>,
    aesthetic: Option<f32>,
    time: Option<i64>,
}

impl Features {
    fn new(p: &PhotoFacts<'_>, mesh: bool) -> Features {
        let s = &p.metrics.sharpness;
        let e = &p.metrics.exposure;
        let main = main_face(p.faces, mesh);
        let readable = |f: &FaceObservation| f.area_ratio >= EYES_MIN_AREA;
        let sharp = |f: &FaceObservation| clean(f.sharpness);
        let (face_area, face_focus, main_open) = match main {
            Some(f) => (f.area_ratio.min(1.0), sharp(f), if readable(f) { openness(f) } else { None }),
            None => (0.0, None, None),
        };
        let other_face_sharp = main.is_some_and(|m| {
            p.faces.iter().any(|f| {
                !std::ptr::eq(f, m)
                    && is_subject(f, mesh)
                    && f.area_ratio >= MAIN_FACE_MIN_AREA
                    && sharp(f).is_some_and(|v| v >= SUBJECT_SHARP_FACE)
            })
        });
        let head_away = main.and_then(|f| f.pose).is_some_and(|pose| {
            let away = |v: f32, limit: f32| v.is_finite() && v.abs() > limit;
            away(pose.yaw, HEAD_AWAY_YAW) || away(pose.pitch, HEAD_AWAY_PITCH) || away(pose.roll, HEAD_AWAY_ROLL)
        });
        let mut group_open = Vec::new();
        let mut group_smiles = Vec::new();
        if let Some(m) = main {
            let comparable: Vec<&FaceObservation> = p
                .faces
                .iter()
                .filter(|f| usable(f))
                .filter(|f| f.area_ratio >= COMPARABLE_FACE_RATIO * m.area_ratio && readable(f))
                .collect();
            let open_vals: Vec<f32> = comparable.iter().filter_map(|f| openness(f)).collect();
            if open_vals.len() >= GROUP_PHOTO_MIN_FACES {
                group_open = open_vals;
            }
            group_smiles = comparable.iter().filter_map(|f| f.expression.and_then(|x| clean(x.smile))).collect();
        }
        let main_smile = main.and_then(|f| f.expression.and_then(|x| clean(x.smile)));
        let smile = if !group_smiles.is_empty() {
            let avg = group_smiles.iter().sum::<f32>() / group_smiles.len() as f32;
            Some(match main_smile {
                Some(ms) => 0.5 * ms + 0.5 * avg,
                None => avg,
            })
        } else {
            main_smile
        };
        let subject =
            p.subject.filter(|s| main.is_none() && s.area_ratio.is_finite() && s.area_ratio >= SUBJECT_MIN_AREA);
        let subject_focus = subject.and_then(|s| clean(s.sharpness));
        let frame_exposure = unit(e.score, 0.0);
        let frame_bright = finite_or(e.mean_luma, 0.5) >= 0.5;
        let sure = |f: &&FaceObservation| f.mesh_presence.is_none_or(|p| p >= SKIN_MESH_PRESENCE);
        let skin = main
            .filter(|f| readable(f))
            .filter(sure)
            .and_then(|f| Some((clean(f.skin_luma)?, clean(f.skin_clipped).unwrap_or(0.0))));
        let subject_over = subject.and_then(|s| s.ev_over).filter(|v| v.is_finite());
        let (exposure, bright) = match (skin, subject_over) {
            (Some((median, clipped)), _) => exposure::with_skin(frame_exposure, frame_bright, median, clipped),
            (None, Some(over)) => (exposure::with_subject(frame_exposure, frame_bright, over), frame_bright),
            (None, None) => (frame_exposure, frame_bright),
        };
        let frame_exposure = skin.map(|_| frame_exposure);
        Features {
            frame_focus: unit(s.score, 0.0),
            motion: unit(s.motion_blur, 0.0),
            face_area,
            face_focus,
            other_face_sharp,
            head_away,
            subject_focus,
            main_open,
            group_open,
            smile,
            exposure,
            bright,
            frame_exposure,
            aesthetic: p.aesthetic.filter(|a| a.is_finite()),
            time: p.exif.captured_at_ms,
        }
    }

    fn subject_sharp(&self, motion_block: f32) -> bool {
        let needed = if self.motion >= motion_block { SUBJECT_SHARP_UNDER_MOTION } else { SUBJECT_SHARP_FACE };
        (self.face_area >= FACE_RELIABLE_AREA && self.face_focus.is_some_and(|f| f >= needed))
            || self.subject_focus.is_some_and(|f| f >= needed)
    }

    fn focus_sub(&self, settings: &CullSettings) -> f32 {
        let base = match self.face_focus.or(self.subject_focus) {
            Some(f) => FACE_FOCUS_WEIGHT * f + (1.0 - FACE_FOCUS_WEIGHT) * self.frame_focus,
            None => self.frame_focus,
        };
        let sharp = self.subject_sharp(Params::new(Sensitivity::Balanced).motion_block);
        let motion = if sharp || !settings.detect_motion_blur { 0.0 } else { self.motion };
        base * (1.0 - MOTION_FOCUS_PENALTY * motion)
    }

    fn exposure_checked(&self, settings: &CullSettings) -> bool {
        if self.bright {
            settings.detect_overexposed
        } else {
            settings.detect_underexposed
        }
    }

    fn eyes_sub(&self) -> Option<f32> {
        if !self.group_open.is_empty() {
            let open = self.group_open.iter().filter(|&&o| o >= EYES_SCORE_CLOSED).count();
            let share = open as f32 / self.group_open.len() as f32;
            let main = self.main_open.unwrap_or(share);
            Some(0.5 * main + 0.5 * share)
        } else {
            self.main_open
        }
    }
}

fn percentile(values: &mut [f32], q: f32) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let pos = q.clamp(0.0, 1.0) * (values.len() - 1) as f32;
    let (i, frac) = (pos.floor() as usize, pos.fract());
    let j = (i + 1).min(values.len() - 1);
    Some(values[i] + frac * (values[j] - values[i]))
}

fn reference(mut values: Vec<f32>, prior: f32) -> f32 {
    let n = values.len() as f32;
    match percentile(&mut values, REF_PERCENTILE) {
        Some(p) => (n * p + REF_PRIOR_WEIGHT * prior) / (n + REF_PRIOR_WEIGHT),
        None => prior,
    }
}

#[derive(Debug, Clone, Copy)]
struct ShootContext {
    focus_ref: f32,
    face_ref: f32,
    exposure_ref: f32,
    aes_median: f32,
    aes_spread: f32,
    aes_n: f32,
}

impl ShootContext {
    fn new(f: &[Features]) -> ShootContext {
        let focus_ref = reference(f.iter().map(|x| x.frame_focus).collect(), FOCUS_REF_PRIOR);
        let face_ref = reference(f.iter().filter_map(|x| x.face_focus).collect(), FACE_REF_PRIOR);
        let exposure_ref = reference(f.iter().map(|x| x.exposure).collect(), EXPOSURE_REF_PRIOR);
        let mut aes: Vec<f32> = f.iter().filter_map(|x| x.aesthetic).collect();
        let aes_n = aes.len() as f32;
        let aes_median = percentile(&mut aes, 0.5).unwrap_or(AES_ABS_CENTER);
        let mut dev: Vec<f32> = aes.iter().map(|a| (a - aes_median).abs()).collect();
        let mad = percentile(&mut dev, 0.5).unwrap_or(0.0);
        ShootContext {
            focus_ref,
            face_ref,
            exposure_ref,
            aes_median,
            aes_spread: (1.4826 * mad).max(AES_SPREAD_MIN),
            aes_n,
        }
    }

    fn aesthetic_z(&self, a: f32) -> f32 {
        let z_rel = (a - self.aes_median) / self.aes_spread;
        let z_abs = (a - AES_ABS_CENTER) / AES_ABS_SPREAD;
        (self.aes_n * z_rel + AES_PRIOR_WEIGHT * z_abs) / (self.aes_n + AES_PRIOR_WEIGHT)
    }
}

fn logistic(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

struct Scored {
    score: f32,
    breakdown: ScoreBreakdown,
}

fn score_one(f: &Features, ctx: &ShootContext, settings: &CullSettings, group_size: usize) -> Scored {
    let focus = f.focus_sub(settings);
    let eyes = f.eyes_sub();
    let aesthetic = f.aesthetic.map(|a| logistic(AES_SLOPE * ctx.aesthetic_z(a)));
    let uniqueness = 1.0 / (group_size.max(1) as f32).sqrt();
    let breakdown = ScoreBreakdown { focus, exposure: f.exposure, eyes, smile: f.smile, aesthetic, uniqueness };

    let mut parts: Vec<(f32, f32)> = Vec::with_capacity(6);
    let mut weakest = 1.0f32;
    if settings.checks_sharpness() {
        parts.push((W_FOCUS, focus));
        weakest = weakest.min(focus);
    }
    if f.exposure_checked(settings) {
        parts.push((W_EXPOSURE, f.exposure));
        weakest = weakest.min(f.exposure);
    }
    if let (true, Some(e)) = (settings.detect_eyes_closed, eyes) {
        parts.push((W_EYES, e));
    }
    if let Some(sm) = f.smile {
        parts.push((W_SMILE, 0.35 + 0.65 * sm));
    }
    parts.push((W_UNIQUENESS, uniqueness));
    if let Some(a) = aesthetic {
        let others: f32 = parts.iter().map(|p| p.0).sum();
        parts.push((others * AESTHETIC_SHARE / (1.0 - AESTHETIC_SHARE), a));
    }
    let wsum: f32 = parts.iter().map(|p| p.0).sum();
    let mean = parts.iter().map(|p| p.0 * p.1).sum::<f32>() / wsum;
    let gate = if weakest < GATE_BELOW { GATE_FLOOR + (1.0 - GATE_FLOOR) / GATE_BELOW * weakest } else { 1.0 };
    let score = (100.0 * mean * gate).clamp(0.0, 100.0);
    Scored { score: if score.is_finite() { score } else { 0.0 }, breakdown }
}

pub(crate) fn ranking_scores(photos: &[PhotoFacts<'_>], settings: &CullSettings) -> Vec<f32> {
    let mesh = mesh_ran(photos);
    let feats: Vec<Features> = photos.iter().map(|p| Features::new(p, mesh)).collect();
    let ctx = ShootContext::new(&feats);
    feats.iter().map(|f| score_one(f, &ctx, settings, 1).score).collect()
}

pub(crate) fn rank_cmp(a: (f32, Option<i64>, &str), b: (f32, Option<i64>, &str)) -> std::cmp::Ordering {
    b.0.total_cmp(&a.0)
        .then_with(|| match (a.1, b.1) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
        .then_with(|| a.2.cmp(b.2))
}

#[derive(Debug, Default, Clone)]
struct Defects {
    block: Vec<Reason>,
    soft: Vec<Reason>,
    obvious: bool,
    eyes_closed: bool,
}

impl Defects {
    fn add(&mut self, level: Level, reason: Reason) {
        match level {
            Level::None => {}
            Level::Soft => self.soft.push(reason),
            Level::Block => self.block.push(reason),
            Level::Obvious => {
                self.block.push(reason);
                self.obvious = true;
            }
        }
    }

    fn blocking(&self) -> bool {
        !self.block.is_empty()
    }
}

fn blur_defects(f: &Features, ctx: &ShootContext, p: &Params, artistic: bool) -> Vec<(Level, Reason)> {
    let motion = if f.motion >= p.motion_obvious {
        Level::Obvious
    } else if f.motion >= p.motion_block {
        Level::Block
    } else if f.motion >= p.motion_soft {
        Level::Soft
    } else {
        Level::None
    };
    let blur = p.focus.level(f.frame_focus, ctx.focus_ref);
    let frame = |level: Level| match level {
        _ if !artistic => level,
        Level::Obvious => Level::Obvious,
        Level::Block => Level::Soft,
        Level::Soft | Level::None => Level::None,
    };
    let mut out = vec![(frame(motion), Reason::MotionBlur)];
    if blur > motion {
        out.push((frame(blur), Reason::Blurry));
    }
    if blur < Level::Block && !artistic && !f.other_face_sharp && !f.head_away {
        if let Some(ff) = f.face_focus {
            let mut level = p.face.level(ff, ctx.face_ref);
            if f.face_area < SUBJECT_BLOCK_AREA {
                level = level.min(Level::Soft);
            }
            out.push((level, Reason::SubjectOutOfFocus));
        }
    }
    out
}

fn defects(f: &Features, ctx: &ShootContext, p: &Params, settings: &CullSettings) -> Defects {
    let mut d = Defects::default();
    let capped = f.subject_sharp(f32::INFINITY) && !f.subject_sharp(p.motion_block);
    if settings.checks_sharpness() && !f.subject_sharp(p.motion_block) {
        for (level, reason) in blur_defects(f, ctx, p, settings.artistic_blur) {
            let wanted = match reason {
                Reason::MotionBlur => settings.detect_motion_blur,
                Reason::Blurry => settings.detect_blur,
                _ => settings.detect_subject_focus,
            };
            if wanted {
                d.add(if capped { level.min(Level::Soft) } else { level }, reason);
            }
        }
    }
    if settings.detect_eyes_closed {
        let mut level = Level::None;
        if !f.group_open.is_empty() {
            let closed = f.group_open.iter().filter(|&&o| o < p.eyes_closed_below).count();
            let share = closed as f32 / f.group_open.len() as f32;
            if share >= p.eyes_group_block {
                level = Level::Block;
            } else if share >= p.eyes_group_soft {
                level = Level::Soft;
            }
        } else if let Some(o) = f.main_open {
            d.eyes_closed = o < p.eyes_closed_below;
            if p.eyes_on_portraits {
                if o < p.eyes_closed_below {
                    level = Level::Block;
                } else if o < p.eyes_closed_below + EYES_SOFT_MARGIN {
                    level = Level::Soft;
                }
            }
        }
        if !p.eyes_can_reject {
            level = level.min(Level::Soft);
        }
        d.add(level, Reason::EyesClosed);
    }
    if f.exposure_checked(settings) {
        let mut level = p.exposure.level(f.exposure, ctx.exposure_ref);
        if let Some(frame) = f.frame_exposure {
            if level > Level::Soft && p.exposure.level(frame, ctx.exposure_ref) < Level::Block {
                level = Level::Soft;
            }
        }
        d.add(level, if f.bright { Reason::Overexposed } else { Reason::Underexposed });
    }
    d
}

struct Decision {
    verdict: Verdict,
    reasons: Vec<Reason>,
    decided: bool,
}

fn emb_norm(v: &[f32]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

fn emb_cosine(a: &[f32], na: f32, b: &[f32], nb: f32) -> f32 {
    if a.len() != b.len() || a.is_empty() || na <= 0.0 || nb <= 0.0 {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let cos = dot / (na * nb);
    if cos.is_finite() {
        cos
    } else {
        0.0
    }
}

pub(crate) fn assess_with_target(
    photos: &[PhotoFacts<'_>],
    groups: &[SimilarGroup],
    scenes: &[Scene],
    settings: &CullSettings,
    target_count: Option<u32>,
) -> Vec<Assessment> {
    let n = photos.len();
    if n == 0 {
        return Vec::new();
    }
    let params = Params::new(settings.sensitivity);
    let keep_per_group = settings.keep_per_group.clamp(1, 5) as usize;
    let mesh = mesh_ran(photos);
    let feats: Vec<Features> = photos.iter().map(|p| Features::new(p, mesh)).collect();
    let ctx = ShootContext::new(&feats);
    let index: HashMap<&str, usize> = {
        let mut m = HashMap::with_capacity(n);
        for (i, p) in photos.iter().enumerate() {
            m.entry(p.id).or_insert(i);
        }
        m
    };

    let mut member_of: Vec<Option<usize>> = vec![None; n];
    let mut stacks: Vec<(u32, GroupKind, Vec<usize>, bool)> = Vec::new();
    for g in groups {
        let sorts = if g.kind == GroupKind::Exact { settings.detect_exact_duplicates } else { settings.group_similar };
        let mut members = Vec::with_capacity(g.photo_ids.len());
        for id in &g.photo_ids {
            if let Some(&i) = index.get(id.as_str()) {
                if member_of[i].is_none() {
                    member_of[i] = Some(stacks.len());
                    members.push(i);
                }
            }
        }
        if members.len() >= 2 {
            stacks.push((g.id, g.kind, members, sorts));
        } else {
            for i in members {
                member_of[i] = None;
            }
        }
    }

    let scored: Vec<Scored> = feats
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let size = member_of[i].map(|g| &stacks[g]).filter(|g| g.3).map_or(1, |g| g.2.len());
            score_one(f, &ctx, settings, size)
        })
        .collect();
    let defects: Vec<Defects> = feats.iter().map(|f| defects(f, &ctx, &params, settings)).collect();
    let key = |i: usize| (scored[i].score, feats[i].time, photos[i].id);

    let mut decisions: Vec<Decision> =
        (0..n).map(|_| Decision { verdict: Verdict::Keep, reasons: Vec::new(), decided: false }).collect();
    let mut group_rank = vec![0u32; n];
    let mut scene_best: Vec<usize> = Vec::new();

    let keys: Vec<CopyKey> = photos
        .iter()
        .map(|p| CopyKey {
            phash: p.metrics.hashes.phash,
            dhash: p.metrics.hashes.dhash,
            focus: p.metrics.sharpness.score,
            luma: p.metrics.exposure.mean_luma,
        })
        .collect();
    let mut copy_sets = if settings.detect_exact_duplicates { exact_copy_sets(&keys) } else { Vec::new() };
    for (_, kind, members, sorts) in &stacks {
        if *kind == GroupKind::Exact && *sorts {
            copy_sets.push(members.clone());
        }
    }
    let mut is_copy = vec![false; n];
    for mut set in copy_sets {
        set.sort_by(|&a, &b| rank_cmp(key(a), key(b)));
        for &i in &set[1..] {
            is_copy[i] = true;
        }
    }
    for i in 0..n {
        if is_copy[i] {
            let d = &mut decisions[i];
            d.verdict = Verdict::Reject;
            d.reasons.push(Reason::ExactDuplicate);
            d.reasons.extend(defects[i].block.iter().copied());
            d.decided = true;
        }
    }

    for (_, kind, members, sorts) in &stacks {
        let mut ranked = members.clone();
        ranked.sort_by(|&a, &b| rank_cmp(key(a), key(b)));
        for (r, &i) in ranked.iter().enumerate() {
            group_rank[i] = r as u32;
        }
        if *kind == GroupKind::Exact || !sorts {
            continue;
        }
        let candidates: Vec<usize> =
            ranked.iter().copied().filter(|&i| !is_copy[i] && !defects[i].blocking()).collect();
        for &i in &ranked {
            if !is_copy[i] && defects[i].blocking() {
                let d = &mut decisions[i];
                d.verdict = Verdict::Reject;
                d.reasons.extend(defects[i].block.iter().copied());
                d.decided = true;
            }
        }
        if candidates.is_empty() {
            if let Some(&best) = ranked.iter().find(|&&i| !is_copy[i] && !defects[i].obvious) {
                decisions[best].verdict = Verdict::Maybe;
            }
            continue;
        }
        let kept_n = keep_per_group.min(candidates.len());
        let kept = &candidates[..kept_n];
        let best_score = scored[kept[0]].score;
        let last_kept = scored[*kept.last().unwrap_or(&candidates[0])].score;
        let kept_eyes_open = kept.iter().any(|&i| !defects[i].eyes_closed);
        let mut alt_used = 0usize;

        for (k, &i) in candidates.iter().enumerate() {
            let d = &mut decisions[i];
            d.decided = true;
            d.reasons.extend(defects[i].soft.iter().copied());
            if k < kept_n {
                if defects[i].soft.is_empty() {
                    d.verdict = Verdict::Keep;
                    scene_best.push(i);
                } else {
                    d.verdict = Verdict::Maybe;
                }
            } else {
                d.reasons.push(Reason::Duplicate);
                if settings.detect_eyes_closed && defects[i].eyes_closed && kept_eyes_open {
                    d.reasons.push(Reason::EyesClosed);
                }
                let good_alt = alt_used < GROUP_ALTERNATE_MAX
                    && defects[i].soft.is_empty()
                    && !defects[i].eyes_closed
                    && scored[i].score >= best_score - GROUP_ALTERNATE_MARGIN;
                if good_alt {
                    d.verdict = Verdict::Alternate;
                    alt_used += 1;
                } else if scored[i].score >= last_kept - params.group_margin {
                    d.verdict = Verdict::Maybe;
                } else {
                    d.verdict = Verdict::Reject;
                }
            }
        }
    }

    for i in 0..n {
        let d = &mut decisions[i];
        if d.decided {
            continue;
        }
        let def = &defects[i];
        if def.blocking() {
            d.verdict = Verdict::Reject;
            d.reasons.extend(def.block.iter().copied());
            d.reasons.extend(def.soft.iter().copied());
            continue;
        }
        d.reasons.extend(def.soft.iter().copied());
        if def.soft.is_empty() {
            d.verdict = Verdict::Keep;
            scene_best.push(i);
        } else {
            d.verdict = Verdict::Maybe;
        }
    }

    if let Some(target) = target_count.filter(|&k| k > 0) {
        let k = target as usize;
        if scene_best.len() > k {
            let mut scene_of: Vec<u32> = vec![0; n];
            for sc in scenes {
                for id in &sc.photo_ids {
                    if let Some(&idx) = index.get(id.as_str()) {
                        scene_of[idx] = sc.id;
                    }
                }
            }
            let mut scene_pool_counts: HashMap<u32, usize> = HashMap::new();
            for &i in &scene_best {
                *scene_pool_counts.entry(scene_of[i]).or_default() += 1;
            }
            let active_scenes = scene_pool_counts.len().max(1);
            let total_pool = scene_best.len() as f32;
            let mut scene_quota: HashMap<u32, f32> = HashMap::new();
            for (&sid, &cnt) in &scene_pool_counts {
                let proportional = (cnt as f32 / total_pool) * k as f32;
                let floor = if k >= active_scenes { 1.0 } else { 0.0 };
                scene_quota.insert(sid, proportional.max(floor));
            }
            let mut scene_picked: HashMap<u32, usize> = HashMap::new();

            let (s_min, s_max) = scene_best
                .iter()
                .map(|&i| scored[i].score)
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
            let s_span = (s_max - s_min).max(1.0);

            let norms: Vec<f32> =
                scene_best.iter().map(|&i| photos[i].embedding.map(emb_norm).unwrap_or(0.0)).collect();
            let mut used = vec![false; scene_best.len()];
            let mut max_sim = vec![0.0f32; scene_best.len()];
            let mut picked_positions: Vec<usize> = Vec::with_capacity(k);

            for _ in 0..k {
                let mut best_pos: Option<usize> = None;
                let mut best_util = f32::NEG_INFINITY;
                for (pos, &idx) in scene_best.iter().enumerate() {
                    if used[pos] {
                        continue;
                    }
                    let norm_q = ((scored[idx].score - s_min) / s_span).clamp(0.0, 1.0);
                    let sid = scene_of[idx];
                    let quota = scene_quota.get(&sid).copied().unwrap_or(0.0);
                    let have = scene_picked.get(&sid).copied().unwrap_or(0) as f32;
                    let chapter_bonus =
                        if quota > 0.0 && have < quota { 0.18 * ((quota - have) / quota).clamp(0.0, 1.0) } else { 0.0 };
                    let sim_raw = max_sim[pos];
                    let redundancy = match photos[idx].embedding_space {
                        EmbeddingSpace::DinoV2 => ((sim_raw - 0.45) / 0.55).clamp(0.0, 1.0),
                        EmbeddingSpace::ClipB32 => ((sim_raw - 0.70) / 0.30).clamp(0.0, 1.0),
                    };
                    let util = 0.68 * norm_q + chapter_bonus - 0.24 * redundancy;
                    let better = match best_pos {
                        None => true,
                        Some(bp) => {
                            if (util - best_util).abs() > 1e-6 {
                                util > best_util
                            } else {
                                rank_cmp(key(idx), key(scene_best[bp])) == std::cmp::Ordering::Less
                            }
                        }
                    };
                    if better {
                        best_util = util;
                        best_pos = Some(pos);
                    }
                }
                let Some(bp) = best_pos else { break };
                used[bp] = true;
                picked_positions.push(bp);
                let chosen = scene_best[bp];
                *scene_picked.entry(scene_of[chosen]).or_default() += 1;
                if let Some(c_emb) = photos[chosen].embedding {
                    let c_norm = norms[bp];
                    let c_space = photos[chosen].embedding_space;
                    for (pos, &idx) in scene_best.iter().enumerate() {
                        if used[pos] || photos[idx].embedding_space != c_space {
                            continue;
                        }
                        if let Some(emb) = photos[idx].embedding {
                            let sim = emb_cosine(c_emb, c_norm, emb, norms[pos]);
                            if sim > max_sim[pos] {
                                max_sim[pos] = sim;
                            }
                        }
                    }
                }
            }

            for (pos, &idx) in scene_best.iter().enumerate() {
                if !used[pos] {
                    decisions[idx].verdict = Verdict::Alternate;
                }
            }
        }
    }

    (0..n)
        .map(|i| {
            let mut reasons = std::mem::take(&mut decisions[i].reasons);
            reasons.sort();
            reasons.dedup();
            Assessment {
                score: (scored[i].score * 10.0).round() / 10.0,
                verdict: decisions[i].verdict,
                reasons,
                group_id: member_of[i].map(|g| stacks[g].0),
                group_rank: group_rank[i],
                breakdown: scored[i].breakdown,
            }
        })
        .collect()
}
