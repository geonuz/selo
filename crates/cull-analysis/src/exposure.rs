//! Exposure in stops off: underexposure is read on the highlights, overexposure on the midtones and
//! clipping, so low-key and high-key photos are not punished. With a face, its skin decides.

use crate::prep::Gray;

const HIGHLIGHT_REF: f32 = 0.80;
const MID_REF_UNDER: f32 = 0.40;
const UNDER_MID_WEIGHT: f32 = 0.30;
const MID_REF_OVER: f32 = 0.50;
const TOP_UNCLIPPED: f32 = 0.995;
const TOP_BLEND: f32 = 0.03;
const TOP_ALLOWANCE: f32 = 0.5;
const LOWKEY_MID_WEIGHT: f32 = 0.10;
const OVER_MID_FREE: f32 = 0.50;
const OVER_CLIP_FREE: f32 = 0.12;
const OVER_CLIP_EV: f32 = 2.5;
pub(crate) const EV50: f32 = 2.0;
const EV_WIDTH: f32 = 0.35;
const SKIN_LOW: f32 = 0.30;
const SKIN_HIGH: f32 = 0.80;
const SKIN_CLIP_FREE: f32 = 0.10;
const SKIN_CLIP_EV: f32 = 3.0;
const SKIN_FRAME_OVER: f32 = 1.0;
const SKIN_FRAME_UNDER: f32 = 1.5;

pub(crate) fn score_of_ev(err: f32) -> f32 {
    (1.0 / (1.0 + ((err - EV50) / EV_WIDTH).exp())).clamp(0.0, 1.0)
}

pub(crate) fn ev_of_score(score: f32) -> f32 {
    let s = score.clamp(1e-4, 1.0 - 1e-4);
    EV50 + EV_WIDTH * (1.0 / s - 1.0).ln()
}

pub(crate) fn skin_ev(median: f32, clipped: f32) -> (f32, f32) {
    let under = stops(SKIN_LOW, median.max(0.005)).max(0.0);
    let over = stops(median, SKIN_HIGH).max(0.0) + SKIN_CLIP_EV * (clipped - SKIN_CLIP_FREE).max(0.0);
    (under, over)
}

pub(crate) fn with_skin(frame_score: f32, frame_bright: bool, median: f32, clipped: f32) -> (f32, bool) {
    let (su, so) = skin_ev(median, clipped);
    let frame = ev_of_score(frame_score).max(0.0);
    let (fu, fo) = if frame_bright { (0.0, frame) } else { (frame, 0.0) };
    let under = su.max(fu.min(su + SKIN_FRAME_UNDER));
    let over = so.max(fo.min(so + SKIN_FRAME_OVER));
    let bright = if over == under { frame_bright } else { over > under };
    (score_of_ev(under.max(over)), bright)
}

const SUBJECT_FRAME_OVER: f32 = 0.5;

pub(crate) fn with_subject(frame_score: f32, frame_bright: bool, subject_over: f32) -> f32 {
    if !frame_bright || !subject_over.is_finite() {
        return frame_score;
    }
    let frame = ev_of_score(frame_score).max(0.0);
    score_of_ev(frame.min(subject_over.max(0.0) + SUBJECT_FRAME_OVER))
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ExposureStats {
    pub mean: f32,
    pub median: f32,
    pub p02: f32,
    pub p98: f32,
    pub p999: f32,
    pub clip_hi: f32,
    pub clip_lo: f32,
    pub contrast: f32,
    pub ev_under: f32,
    pub ev_over: f32,
    pub score: f32,
}

fn srgb_to_linear(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn stops(a: f32, b: f32) -> f32 {
    (srgb_to_linear(a).max(1e-6) / srgb_to_linear(b).max(1e-6)).log2()
}

fn quantile(hist: &[u32; 256], n: u64, q: f32) -> f32 {
    let target = (q.clamp(0.0, 1.0) as f64 * n as f64).max(0.5);
    let mut cum = 0f64;
    for (k, &c) in hist.iter().enumerate() {
        let c = c as f64;
        if c > 0.0 && cum + c >= target {
            let frac = ((target - cum) / c) as f32;
            return ((k as f32 - 0.5 + frac) / 255.0).clamp(0.0, 1.0);
        }
        cum += c;
    }
    1.0
}

pub(crate) fn exposure(g: &Gray) -> ExposureStats {
    if g.is_empty() {
        return ExposureStats::default();
    }
    // Four histograms: consecutive equal pixels would otherwise stall on the same counter.
    let mut sub = [[0u32; 256]; 4];
    let bin = |v: f32| ((v + 0.5) as u32).min(255) as usize;
    let (chunks, rest) = g.px.as_chunks::<4>();
    for &v in rest {
        sub[0][bin(v)] += 1;
    }
    for c in chunks {
        sub[0][bin(c[0])] += 1;
        sub[1][bin(c[1])] += 1;
        sub[2][bin(c[2])] += 1;
        sub[3][bin(c[3])] += 1;
    }
    let mut hist = [0u32; 256];
    for (k, h) in hist.iter_mut().enumerate() {
        *h = sub[0][k] + sub[1][k] + sub[2][k] + sub[3][k];
    }
    let n = g.px.len() as u64;
    let (mut sum, mut sum2) = (0f64, 0f64);
    for (k, &c) in hist.iter().enumerate() {
        let u = k as f64 / 255.0;
        sum += c as f64 * u;
        sum2 += c as f64 * u * u;
    }
    let mean = (sum / n as f64) as f32;
    let var = (sum2 / n as f64 - (sum / n as f64).powi(2)).max(0.0);
    let clip_hi = hist[250..].iter().map(|&c| c as u64).sum::<u64>() as f32 / n as f32;
    let clip_lo = hist[..=5].iter().map(|&c| c as u64).sum::<u64>() as f32 / n as f32;
    let median = quantile(&hist, n, 0.5);
    let p02 = quantile(&hist, n, 0.02);
    let p98 = quantile(&hist, n, 0.98);
    let p999 = quantile(&hist, n, 0.999);

    let hl98 = stops(HIGHLIGHT_REF, p98.max(0.02)).clamp(0.0, 8.0);
    let hl_top = stops(HIGHLIGHT_REF, p999.max(0.02)).clamp(0.0, 8.0);
    let c = ((TOP_UNCLIPPED - p999) / TOP_BLEND).clamp(0.0, 1.0);
    let hl = hl98 + c * ((hl_top + TOP_ALLOWANCE).min(hl98) - hl98);
    let lowkey_weight = LOWKEY_MID_WEIGHT + (UNDER_MID_WEIGHT - LOWKEY_MID_WEIGHT) * (hl_top - 0.5).clamp(0.0, 1.0);
    let mid_weight = UNDER_MID_WEIGHT + c * (lowkey_weight - UNDER_MID_WEIGHT);
    let md = stops(MID_REF_UNDER, median.max(0.01)).clamp(0.0, 10.0);
    let ev_under = hl + mid_weight * (md - hl).max(0.0);
    let md_over = (stops(median, MID_REF_OVER) - OVER_MID_FREE).max(0.0);
    let ev_over = md_over + OVER_CLIP_EV * (clip_hi - OVER_CLIP_FREE).max(0.0);
    let score = score_of_ev(ev_under.max(ev_over));

    ExposureStats {
        mean,
        median,
        p02,
        p98,
        p999,
        clip_hi,
        clip_lo,
        contrast: var.sqrt() as f32,
        ev_under,
        ev_over,
        score: score.clamp(0.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gray_ramp(lo: f32, hi: f32) -> Gray {
        let (w, h) = (256, 64);
        let px = (0..w * h).map(|i| lo + (hi - lo) * (i % w) as f32 / (w - 1) as f32).collect();
        Gray { w, h, px }
    }

    #[test]
    fn full_ramp_is_well_exposed() {
        let e = exposure(&gray_ramp(0.0, 255.0));
        assert!((e.mean - 0.5).abs() < 0.01);
        assert!((e.median - 0.5).abs() < 0.01);
        assert!(e.score > 0.9, "{e:?}");
        assert!(e.clip_hi > 0.01 && e.clip_hi < 0.03);
    }

    #[test]
    fn black_frame_is_underexposed() {
        let e = exposure(&gray_ramp(0.0, 12.0));
        assert!(e.score < 0.05, "{e:?}");
        assert!(e.shadows_heavy());
    }

    #[test]
    fn white_frame_is_overexposed() {
        let e = exposure(&gray_ramp(250.0, 255.0));
        assert!(e.score < 0.05, "{e:?}");
    }

    #[test]
    fn ev_and_score_round_trip() {
        for ev in [0.5f32, 1.5, 2.0, 2.7] {
            assert!((ev_of_score(score_of_ev(ev)) - ev).abs() < 1e-3, "{ev}");
        }
    }

    #[test]
    fn the_face_skin_decides_on_portraits() {
        let frame = score_of_ev(2.6);
        assert!(frame < 0.2);
        let (s, bright) = with_skin(frame, true, 0.62, 0.0);
        assert!(s > 0.9 && bright, "{s}");
        let (s, _) = with_skin(score_of_ev(2.2), false, 0.55, 0.0);
        assert!(s > 0.75, "{s}");
        let (s, bright) = with_skin(score_of_ev(0.5), true, 0.98, 0.6);
        assert!(s < 0.4 && bright, "{s}");
        assert!(with_skin(score_of_ev(0.5), true, 1.0, 1.0).0 < 0.02);
        let (s, bright) = with_skin(score_of_ev(0.6), true, 0.04, 0.0);
        assert!(s < 0.1 && !bright, "{s}");
        let (s, bright) = with_skin(score_of_ev(3.0), false, 0.24, 0.0);
        assert!(s < 0.5 && !bright, "{s}");
        assert!(with_skin(score_of_ev(1.2), false, 0.27, 0.0).0 > 0.9);
    }

    impl ExposureStats {
        fn shadows_heavy(&self) -> bool {
            self.clip_lo > 0.3
        }
    }
}
