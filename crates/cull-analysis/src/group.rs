//! Groups of similar shots and scenes.
//!
//! # Groups
//!
//! 1. Exact copies (identical pHash *and* dHash, flat frames excepted, and
//!    the same focus score and mean luma within 0.02 / 0.01 — a blurred or
//!    re-exposed frame of a static scene keeps the hashes but is not a copy)
//!    are collapsed onto one representative (the earliest timed copy).
//! 2. Photos are walked in capture order, those without capture time after
//!    them in the order given (natural file-name order, which is shooting
//!    order). Each joins the most alike of the `RECENT_SETUPS` last groups,
//!    or starts a new one. To join, a photo must come
//!    * from the same camera: different serial numbers never group; when a
//!      serial is missing, different make/model never do;
//!    * soon enough: at most `group_window_s` (`SETUP_MIN_WINDOW_MS` at least)
//!      after the group's last photo and `MAX_SETUP_SPAN_MS` after its first;
//!      without capture time, `SETUP_UNTIMED_GAP` and
//!      `MAX_SETUP_UNTIMED_SPAN` positions;
//!    * and look alike: embedding cosine with the group's centroid, and with
//!      its first photo so that a group cannot drift
//!      (`setup_cosine_thresholds`); pHash distance to the first photo ≤
//!      `PHASH_SIMILAR_MAX` without comparable embeddings.
//!
//!    Poses do not split a group: at an event, forty shots of a family in
//!    front of one backdrop are one choice to make.
//! 3. Copies rejoin their representative's group. A set of copies whose
//!    representative stayed alone becomes an `Exact` group.
//! 4. Kind: `Exact` when every member is a copy of the same image, `Burst`
//!    when every member has a capture time and consecutive members are at
//!    most `BURST_GAP_MS` apart, otherwise `Similar`. Members are ordered
//!    best first (score, then time, then id); groups are ordered by their
//!    first capture time (groups without time last), then by input position,
//!    and numbered from 1.
//!
//! Groups are built whatever `settings.group_similar` says: it only decides
//! whether `assess_with_target` sets the members after the best aside, and
//! the review stacks them either way. When `settings.detect_exact_duplicates`
//! is off there is no `Exact` group: a set of copies is a `Burst` or
//! `Similar` group like any near-identical shots.

use crate::hash::{exact_copy_sets, hamming, CopyKey};
use crate::score::{rank_cmp, ranking_scores};
use crate::{EmbeddingSpace, PhotoFacts};
use cull_types::{CullSettings, GroupKind, Scene, SimilarGroup};
use std::collections::HashMap;

/// pHash Hamming distance at or below which two shots are similar.
pub(crate) const PHASH_SIMILAR_MAX: u32 = 10;
/// Consecutive members at most this far apart make a `Burst`.
pub(crate) const BURST_GAP_MS: i64 = 2_000;
fn norm(v: &[f32]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

/// Same camera body as far as we can tell.
fn same_camera(a: &PhotoFacts<'_>, b: &PhotoFacts<'_>) -> bool {
    fn clean(s: &Option<String>) -> Option<&str> {
        s.as_deref().map(str::trim).filter(|s| !s.is_empty())
    }
    if let (Some(x), Some(y)) = (clean(&a.exif.camera_serial), clean(&b.exif.camera_serial)) {
        return x == y;
    }
    let model = |p: &PhotoFacts<'_>| {
        Some((clean(&p.exif.camera_make)?.to_ascii_lowercase(), clean(&p.exif.camera_model)?.to_ascii_lowercase()))
    };
    match (model(a), model(b)) {
        (Some(x), Some(y)) => x == y,
        _ => true,
    }
}

/// Maximum gap (ms) between consecutive shots of one setup (e.g. posing in
/// front of a hanok gate for a few minutes).
const SETUP_MIN_WINDOW_MS: i64 = 180 * 1000;
/// Maximum total duration (ms) of one setup group (15 minutes).
const MAX_SETUP_SPAN_MS: i64 = 15 * 60 * 1000;
/// For untimed photos (EXIF timestamps stripped by studio export), how far
/// apart in file order consecutive shots of the same setup may sit, and max span.
const SETUP_UNTIMED_GAP: usize = 20;
const MAX_SETUP_UNTIMED_SPAN: usize = 150;
/// Number of recent active setup clusters checked so alternating angles
/// (wide <-> close-up) stay cleanly separated without fragmenting.
const RECENT_SETUPS: usize = 4;

/// Cosine thresholds for setup-level grouping (`(centroid_min, anchor_min)`).
/// Calibrated on real event shoots: DINOv2 separates same setup (~0.91–0.99)
/// from different scenes (~0.10–0.45) cleanly at ~0.80.
fn setup_cosine_thresholds(space: EmbeddingSpace, user: f32) -> (f32, f32) {
    let min = match space {
        EmbeddingSpace::DinoV2 => (0.80 + 1.5 * (user - 0.90)).clamp(0.65, 0.95),
        EmbeddingSpace::ClipB32 => (0.89 + 0.8 * (user - 0.90)).clamp(0.80, 0.97),
    };
    (min, (min - 0.08).max(0.55))
}

fn cosine_unit(a: &[f32], na: f32, b: &[f32], nb: f32) -> f32 {
    if a.len() != b.len() || a.is_empty() || na <= 0.0 || nb <= 0.0 {
        return -1.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let cos = dot / (na * nb);
    if cos.is_finite() {
        cos
    } else {
        -1.0
    }
}

struct SetupCluster {
    members: Vec<usize>,
    anchor: usize,
    space: Option<EmbeddingSpace>,
    centroid: Option<Vec<f32>>,
    centroid_norm: f32,
    last_time: Option<i64>,
    first_time: Option<i64>,
    first_pos: usize,
    last_pos: usize,
}

impl SetupCluster {
    fn new(idx: usize, pos: usize, photo: &PhotoFacts<'_>, photo_norm: f32) -> Self {
        let (space, centroid, centroid_norm) = match photo.embedding {
            Some(e) if !e.is_empty() && photo_norm > 0.0 => (Some(photo.embedding_space), Some(e.to_vec()), photo_norm),
            _ => (None, None, 0.0),
        };
        let t = photo.exif.captured_at_ms;
        SetupCluster {
            members: vec![idx],
            anchor: idx,
            space,
            centroid,
            centroid_norm,
            last_time: t,
            first_time: t,
            first_pos: pos,
            last_pos: pos,
        }
    }

    fn push(&mut self, idx: usize, pos: usize, photo: &PhotoFacts<'_>) {
        let k = self.members.len() as f32;
        self.members.push(idx);
        if let (Some(c), Some(e)) = (self.centroid.as_mut(), photo.embedding) {
            if c.len() == e.len() {
                for (cv, &ev) in c.iter_mut().zip(e.iter()) {
                    *cv = (*cv * k + ev) / (k + 1.0);
                }
                self.centroid_norm = norm(c);
            }
        }
        if let Some(t) = photo.exif.captured_at_ms {
            self.first_time = Some(self.first_time.map_or(t, |lo| lo.min(t)));
            self.last_time = Some(self.last_time.map_or(t, |hi| hi.max(t)));
        }
        self.first_pos = self.first_pos.min(pos);
        self.last_pos = self.last_pos.max(pos);
    }
}

/// Group photos of the same setup/composition (selo event-culling grouping).
///
/// Running-centroid embedding similarity, without single-face pose splitting: multi-person event photos taken at
/// the same backdrop (even 40–60 shots over a few minutes, with or without
/// EXIF timestamps) collapse cleanly into one stack.
pub(crate) fn group_setups(photos: &[PhotoFacts<'_>], settings: &CullSettings) -> Vec<SimilarGroup> {
    let n = photos.len();
    if n < 2 {
        return Vec::new();
    }
    let phash: Vec<u64> = photos.iter().map(|p| p.metrics.hashes.phash).collect();
    let time = |i: usize| photos[i].exif.captured_at_ms;
    let order_key = |i: usize| (time(i).is_none(), time(i).unwrap_or(0), photos[i].id);

    // 1. Exact copies → representative.
    let keys: Vec<CopyKey> = photos
        .iter()
        .map(|p| CopyKey {
            phash: p.metrics.hashes.phash,
            dhash: p.metrics.hashes.dhash,
            focus: p.metrics.sharpness.score,
            luma: p.metrics.exposure.mean_luma,
        })
        .collect();
    let mut rep: Vec<usize> = (0..n).collect();
    let mut copies: Vec<Vec<usize>> = Vec::new();
    for mut set in exact_copy_sets(&keys) {
        set.sort_by_key(|&i| order_key(i));
        for &i in &set {
            rep[i] = set[0];
        }
        copies.push(set);
    }

    let norms: Vec<f32> = photos.iter().map(|p| p.embedding.map(norm).unwrap_or(0.0)).collect();
    let window_ms = ((settings.group_window_s.max(0.0) as f64 * 1000.0).min(1e15) as i64).max(SETUP_MIN_WINDOW_MS);

    // Walk representatives in capture order (untimed photos preserve input order,
    // which the engine keeps in natural file-name order).
    let mut order: Vec<usize> = (0..n).filter(|&i| rep[i] == i).collect();
    let mut timed: Vec<usize> = order.iter().copied().filter(|&i| time(i).is_some()).collect();
    timed.sort_by_key(|&i| order_key(i));
    let untimed: Vec<usize> = order.into_iter().filter(|&i| time(i).is_none()).collect();
    order = timed;
    order.extend(untimed);

    let mut clusters: Vec<SetupCluster> = Vec::new();
    let mut cluster_of: Vec<Option<usize>> = vec![None; n];

    for (pos, &idx) in order.iter().enumerate() {
        let photo = &photos[idx];
        let p_norm = norms[idx];
        let p_time = time(idx);

        let mut best: Option<(usize, f32)> = None;
        let start = clusters.len().saturating_sub(RECENT_SETUPS);
        for c_idx in (start..clusters.len()).rev() {
            let cl = &clusters[c_idx];
            if !same_camera(&photos[cl.anchor], photo) {
                continue;
            }
            // Time / position window checks.
            match (cl.last_time, p_time) {
                (Some(lt), Some(pt)) => {
                    if pt.saturating_sub(lt) > window_ms {
                        continue;
                    }
                    if let Some(ft) = cl.first_time {
                        if pt.saturating_sub(ft) > MAX_SETUP_SPAN_MS {
                            continue;
                        }
                    }
                }
                (None, None) => {
                    if pos.saturating_sub(cl.last_pos) > SETUP_UNTIMED_GAP
                        || pos.saturating_sub(cl.first_pos) > MAX_SETUP_UNTIMED_SPAN
                    {
                        continue;
                    }
                }
                _ => continue,
            }

            // Visual similarity check: embedding centroid + anchor anti-drift,
            // falling back to pHash when embeddings are absent.
            let score = match (&cl.centroid, cl.space, photo.embedding) {
                (Some(c), Some(sp), Some(emb)) if sp == photo.embedding_space && p_norm > 0.0 => {
                    let (cos_min, anchor_min) = setup_cosine_thresholds(sp, settings.similarity_threshold);
                    let sim_c = cosine_unit(c, cl.centroid_norm, emb, p_norm);
                    if sim_c < cos_min {
                        continue;
                    }
                    if let Some(a_emb) = photos[cl.anchor].embedding {
                        let sim_a = cosine_unit(a_emb, norms[cl.anchor], emb, p_norm);
                        if sim_a < anchor_min {
                            continue;
                        }
                    }
                    sim_c
                }
                _ => {
                    let dist = hamming(phash[cl.anchor], phash[idx]);
                    if dist > PHASH_SIMILAR_MAX {
                        continue;
                    }
                    1.0 - (dist as f32 / 64.0)
                }
            };

            if best.is_none_or(|(_, s)| score > s) {
                best = Some((c_idx, score));
            }
        }

        if let Some((c_idx, _)) = best {
            clusters[c_idx].push(idx, pos, photo);
            cluster_of[idx] = Some(c_idx);
        } else {
            let c_idx = clusters.len();
            clusters.push(SetupCluster::new(idx, pos, photo, p_norm));
            cluster_of[idx] = Some(c_idx);
        }
    }

    // Re-attach exact copies to their representative's cluster.
    let mut by_cluster: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, &r) in rep.iter().enumerate() {
        if let Some(c) = cluster_of[r] {
            by_cluster.entry(c).or_default().push(i);
        }
    }
    let copy_of: HashMap<usize, usize> =
        copies.iter().enumerate().flat_map(|(c, set)| set.iter().map(move |&i| (i, c))).collect();

    let scores = ranking_scores(photos, settings);
    let mut groups: Vec<(GroupKind, Vec<usize>)> = Vec::new();
    for (_, mut members) in by_cluster {
        if members.len() < 2 {
            continue;
        }
        let one_image = settings.detect_exact_duplicates && {
            let c = copy_of.get(&members[0]);
            c.is_some() && members.iter().all(|i| copy_of.get(i) == c)
        };
        let kind = if one_image {
            GroupKind::Exact
        } else {
            let mut ts: Vec<i64> = members.iter().filter_map(|&i| time(i)).collect();
            ts.sort_unstable();
            if ts.len() == members.len() && ts.windows(2).all(|w| w[1] - w[0] <= BURST_GAP_MS) {
                GroupKind::Burst
            } else {
                GroupKind::Similar
            }
        };
        members.sort_by(|&a, &b| rank_cmp((scores[a], time(a), photos[a].id), (scores[b], time(b), photos[b].id)));
        groups.push((kind, members));
    }
    groups.sort_by_key(|(_, m)| {
        let first = m.iter().filter_map(|&i| time(i)).min();
        let min_pos = m.iter().copied().min().unwrap_or(0);
        (first.is_none(), first.unwrap_or(0), min_pos)
    });
    groups
        .into_iter()
        .enumerate()
        .map(|(k, (kind, members))| SimilarGroup {
            id: k as u32 + 1,
            kind,
            photo_ids: members.iter().map(|&i| photos[i].id.to_string()).collect(),
        })
        .collect()
}

pub(crate) fn split_scenes(photos: &[PhotoFacts<'_>], settings: &CullSettings) -> Vec<Scene> {
    let mut timed: Vec<(i64, &str)> = photos.iter().filter_map(|p| p.exif.captured_at_ms.map(|t| (t, p.id))).collect();
    timed.sort_unstable();
    let gap_ms = (settings.scene_gap_s.max(0.0) as f64 * 1000.0).min(1e15) as i64;
    let mut scenes: Vec<Scene> = Vec::new();
    for (t, id) in timed {
        match scenes.last_mut() {
            Some(s) if t.saturating_sub(s.end_ms.unwrap_or(t)) <= gap_ms => {
                s.end_ms = Some(t);
                s.photo_ids.push(id.to_string());
            }
            _ => scenes.push(Scene {
                id: scenes.len() as u32 + 1,
                start_ms: Some(t),
                end_ms: Some(t),
                photo_ids: vec![id.to_string()],
                label: None,
            }),
        }
    }
    let mut untimed: Vec<&str> = photos.iter().filter(|p| p.exif.captured_at_ms.is_none()).map(|p| p.id).collect();
    if !untimed.is_empty() {
        untimed.sort_unstable();
        scenes.push(Scene {
            id: scenes.len() as u32 + 1,
            start_ms: None,
            end_ms: None,
            photo_ids: untimed.into_iter().map(str::to_string).collect(),
            label: None,
        });
    }
    scenes
}

/// Split the shoot into scenes: by EXIF capture-time gaps when timestamps are
/// available, or by visual scene transitions (embedding window similarity
/// drops) when timestamps were stripped by studio JPEG export.
pub(crate) fn split_scenes_visual(photos: &[PhotoFacts<'_>], settings: &CullSettings) -> Vec<Scene> {
    if photos.is_empty() {
        return Vec::new();
    }
    let timed_count = photos.iter().filter(|p| p.exif.captured_at_ms.is_some()).count();
    if timed_count * 2 >= photos.len() {
        return split_scenes(photos, settings);
    }
    let n = photos.len();
    if n < 16 {
        return vec![Scene {
            id: 1,
            start_ms: None,
            end_ms: None,
            photo_ids: photos.iter().map(|p| p.id.to_string()).collect(),
            label: None,
        }];
    }
    // Find visual chapter boundaries where sliding-window mean embeddings shift.
    let win = (n / 40).clamp(3, 8);
    let min_chapter = (n / 10).max(12);
    let max_chapters = 7usize;
    let avg_emb = |range: std::ops::Range<usize>| -> Option<(Vec<f32>, f32)> {
        let mut acc: Option<Vec<f32>> = None;
        let mut count = 0usize;
        for i in range {
            if let Some(e) = photos[i].embedding {
                if !e.is_empty() {
                    match &mut acc {
                        None => acc = Some(e.to_vec()),
                        Some(a) if a.len() == e.len() => {
                            for (av, &ev) in a.iter_mut().zip(e.iter()) {
                                *av += ev;
                            }
                        }
                        _ => continue,
                    }
                    count += 1;
                }
            }
        }
        let v = acc?;
        if count == 0 {
            return None;
        }
        let nrm = norm(&v);
        (nrm > 0.0).then_some((v, nrm))
    };

    let mut dips: Vec<(usize, f32)> = Vec::new();
    for i in min_chapter..n.saturating_sub(min_chapter) {
        if let (Some((left, nl)), Some((right, nr))) = (avg_emb(i.saturating_sub(win)..i), avg_emb(i..(i + win).min(n)))
        {
            let sim = cosine_unit(&left, nl, &right, nr);
            if sim < 0.72 {
                dips.push((i, sim));
            }
        }
    }
    // Pick strongest non-overlapping boundaries (lowest similarity first).
    dips.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut cuts: Vec<usize> = Vec::new();
    for (idx, _) in dips {
        if cuts.len() >= max_chapters - 1 {
            break;
        }
        if cuts.iter().all(|&c| c.abs_diff(idx) >= min_chapter) {
            cuts.push(idx);
        }
    }
    cuts.sort_unstable();

    // Fallback: if embeddings were missing or uniform on a large shoot, split into 4 segments.
    if cuts.is_empty() && n >= 40 {
        for k in 1..4 {
            cuts.push((n * k) / 4);
        }
    }

    let mut scenes = Vec::with_capacity(cuts.len() + 1);
    let mut start = 0usize;
    for end in cuts.into_iter().chain(std::iter::once(n)) {
        if end > start {
            scenes.push(Scene {
                id: scenes.len() as u32 + 1,
                start_ms: None,
                end_ms: None,
                photo_ids: photos[start..end].iter().map(|p| p.id.to_string()).collect(),
                label: None,
            });
            start = end;
        }
    }
    scenes
}
