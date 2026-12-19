//! Multi-axis zero-shot CLIP chapter topic composition.
//!
//! Instead of picking a single static sentence from a small fixed list, each
//! visual/time chapter's CLIP centroid is scored independently along two axes:
//!   1. **Setting / Venue** (e.g. 한옥 대문, 한옥 마당, 한옥 실내, 정원, 해변, 예식장, 카페…)
//!   2. **Subject / Composition** (e.g. 아기 독사진, 부모와 아기, 커플, 가족 단체, 소품…)
//!
//! The two axes are dynamically composed (200+ natural combinations) using
//! scene-relative contrastive debiasing and face-count consistency so any shoot
//! — doljanchi, wedding, travel, studio, or everyday snapshots — receives
//! concise, content-aware chapter summaries with zero extra model downloads.

use crate::store::AnalysisRow;
use cull_types::{EventType, Scene};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicAxis {
    Setting,
    Subject,
}

#[derive(Debug, Clone, Copy)]
pub struct TopicDef {
    pub id: &'static str,
    pub axis: TopicAxis,
    pub ko: &'static str,
    pub en: &'static str,
    pub prompt: &'static str,
    /// Optional event-type affinity (`None` = universal across any shoot).
    pub event: Option<EventType>,
    /// Expected average face-count band `(min, max)` for Subject calibration.
    pub face_band: Option<(f32, f32)>,
}

/// Prompt definitions encoded once per CLIP embedding dimension (`Engine::topic_embeddings`).
pub const TOPICS: &[TopicDef] = &[
    // --- Axis 1: Setting / Venue (16) ---
    TopicDef {
        id: "set_hanok_gate",
        axis: TopicAxis::Setting,
        ko: "한옥 대문",
        en: "Hanok Gate",
        prompt: "a photo taken in front of a traditional Korean wooden hanok gate and tiled roof outdoors",
        event: Some(EventType::Doljanchi),
        face_band: None,
    },
    TopicDef {
        id: "set_hanok_yard",
        axis: TopicAxis::Setting,
        ko: "한옥 마당",
        en: "Hanok Courtyard",
        prompt: "a photo taken outdoors in a traditional Korean hanok courtyard garden with stone wall and trees",
        event: Some(EventType::Doljanchi),
        face_band: None,
    },
    TopicDef {
        id: "set_hanok_room",
        axis: TopicAxis::Setting,
        ko: "한옥 실내",
        en: "Hanok Interior",
        prompt: "a photo taken inside a traditional Korean wooden hanok room with sliding paper doors and floor",
        event: Some(EventType::Doljanchi),
        face_band: None,
    },
    TopicDef {
        id: "set_doljabi",
        axis: TopicAxis::Setting,
        ko: "돌상",
        en: "Doljabi Table",
        prompt: "a photo at a traditional Korean first birthday doljanchi celebration table decorated with flowers cake and rice cakes",
        event: Some(EventType::Doljanchi),
        face_band: None,
    },
    TopicDef {
        id: "set_bridal_suite",
        axis: TopicAxis::Setting,
        ko: "신부대기실",
        en: "Bridal Suite",
        prompt: "a photo inside a bright floral wedding bridal waiting suite with a sofa and bouquet",
        event: Some(EventType::Wedding),
        face_band: None,
    },
    TopicDef {
        id: "set_wedding_hall",
        axis: TopicAxis::Setting,
        ko: "예식장",
        en: "Ceremony Hall",
        prompt: "a photo inside a wedding ceremony hall with aisle flowers stage and seated guests",
        event: Some(EventType::Wedding),
        face_band: None,
    },
    TopicDef {
        id: "set_banquet",
        axis: TopicAxis::Setting,
        ko: "연회장",
        en: "Banquet Hall",
        prompt: "a photo in a banquet hall or reception restaurant with dining tables glasses and warm lights",
        event: Some(EventType::Wedding),
        face_band: None,
    },
    TopicDef {
        id: "set_garden",
        axis: TopicAxis::Setting,
        ko: "정원",
        en: "Garden",
        prompt: "an outdoor photo in a green park garden with trees grass and natural sunlight",
        event: None,
        face_band: None,
    },
    TopicDef {
        id: "set_nature",
        axis: TopicAxis::Setting,
        ko: "자연",
        en: "Nature",
        prompt: "an outdoor photo surrounded by forest mountains foliage or open nature scenery",
        event: None,
        face_band: None,
    },
    TopicDef {
        id: "set_beach",
        axis: TopicAxis::Setting,
        ko: "해변",
        en: "Beach",
        prompt: "an outdoor photo at a sandy beach ocean coast or waterfront with sky",
        event: None,
        face_band: None,
    },
    TopicDef {
        id: "set_street",
        axis: TopicAxis::Setting,
        ko: "거리",
        en: "Street",
        prompt: "an outdoor urban street photo with architecture buildings sidewalks or city backdrop",
        event: None,
        face_band: None,
    },
    TopicDef {
        id: "set_cafe",
        axis: TopicAxis::Setting,
        ko: "카페",
        en: "Cafe",
        prompt: "an indoor photo inside a cozy cafe or restaurant with tables coffee and warm lighting",
        event: None,
        face_band: None,
    },
    TopicDef {
        id: "set_studio",
        axis: TopicAxis::Setting,
        ko: "스튜디오",
        en: "Studio",
        prompt: "a clean photo shot in a bright photography studio with minimal backdrop and soft lighting",
        event: None,
        face_band: None,
    },
    TopicDef {
        id: "set_indoor",
        axis: TopicAxis::Setting,
        ko: "실내",
        en: "Indoor",
        prompt: "an indoor photo taken inside a bright home room or interior space",
        event: None,
        face_band: None,
    },
    TopicDef {
        id: "set_outdoor",
        axis: TopicAxis::Setting,
        ko: "야외",
        en: "Outdoor",
        prompt: "an outdoor daylight photo taken outside under open sky",
        event: None,
        face_band: None,
    },
    TopicDef {
        id: "set_night",
        axis: TopicAxis::Setting,
        ko: "야간",
        en: "Evening",
        prompt: "an evening or night photo with warm city lights fairy lights or dark sky",
        event: None,
        face_band: None,
    },
    // --- Axis 2: Subject / Composition (14) ---
    TopicDef {
        id: "sub_baby_solo",
        axis: TopicAxis::Subject,
        ko: "아기 독사진",
        en: "Baby Portrait",
        prompt: "a solo portrait of a baby or toddler sitting or standing alone",
        event: Some(EventType::Doljanchi),
        face_band: Some((0.7, 1.45)),
    },
    TopicDef {
        id: "sub_baby_closeup",
        axis: TopicAxis::Subject,
        ko: "아기 클로즈업",
        en: "Baby Close-up",
        prompt: "a close-up portrait focusing on a cute baby face smiling or looking at the camera",
        event: Some(EventType::Doljanchi),
        face_band: Some((0.7, 1.6)),
    },
    TopicDef {
        id: "sub_parents_baby",
        axis: TopicAxis::Subject,
        ko: "부모와 아기",
        en: "Parents & Baby",
        prompt: "a mother and father together holding or playing with their baby",
        event: Some(EventType::Doljanchi),
        face_band: Some((2.1, 3.6)),
    },
    TopicDef {
        id: "sub_mom_baby",
        axis: TopicAxis::Subject,
        ko: "엄마와 아기",
        en: "Mother & Baby",
        prompt: "a mother holding smiling at or tenderly caring for her baby",
        event: Some(EventType::Doljanchi),
        face_band: Some((1.4, 2.4)),
    },
    TopicDef {
        id: "sub_dad_baby",
        axis: TopicAxis::Subject,
        ko: "아빠와 아기",
        en: "Father & Baby",
        prompt: "a father holding lifting or smiling with his baby",
        event: Some(EventType::Doljanchi),
        face_band: Some((1.4, 2.4)),
    },
    TopicDef {
        id: "sub_bride_solo",
        axis: TopicAxis::Subject,
        ko: "신부 독사진",
        en: "Bridal Portrait",
        prompt: "a solo portrait of a bride in a white wedding dress and veil",
        event: Some(EventType::Wedding),
        face_band: Some((0.7, 1.45)),
    },
    TopicDef {
        id: "sub_bride_groom",
        axis: TopicAxis::Subject,
        ko: "신랑 신부",
        en: "Bride & Groom",
        prompt: "a bride in a white dress and groom in a suit posing together",
        event: Some(EventType::Wedding),
        face_band: Some((1.6, 2.5)),
    },
    TopicDef {
        id: "sub_couple",
        axis: TopicAxis::Subject,
        ko: "커플",
        en: "Couple",
        prompt: "two people or a romantic couple posing or walking together",
        event: None,
        face_band: Some((1.6, 2.5)),
    },
    TopicDef {
        id: "sub_family_group",
        axis: TopicAxis::Subject,
        ko: "가족 단체",
        en: "Family Group",
        prompt: "a formal group portrait of an extended family with grandparents parents and children",
        event: None,
        face_band: Some((3.2, 25.0)),
    },
    TopicDef {
        id: "sub_group",
        axis: TopicAxis::Subject,
        ko: "단체 인물",
        en: "Group Portrait",
        prompt: "a group portrait photo of many friends or guests standing together in rows",
        event: None,
        face_band: Some((4.0, 50.0)),
    },
    TopicDef {
        id: "sub_solo",
        axis: TopicAxis::Subject,
        ko: "인물 독사진",
        en: "Solo Portrait",
        prompt: "a portrait photo of one single person posing",
        event: None,
        face_band: Some((0.7, 1.4)),
    },
    TopicDef {
        id: "sub_closeup",
        axis: TopicAxis::Subject,
        ko: "클로즈업",
        en: "Close-up",
        prompt: "an intimate close-up portrait focusing tightly on faces and expressions",
        event: None,
        face_band: Some((0.8, 2.5)),
    },
    TopicDef {
        id: "sub_pet",
        axis: TopicAxis::Subject,
        ko: "반려동물",
        en: "Pet",
        prompt: "a photo featuring a cute dog puppy or cat pet",
        event: None,
        face_band: Some((0.0, 1.5)),
    },
    TopicDef {
        id: "sub_details",
        axis: TopicAxis::Subject,
        ko: "디테일",
        en: "Details",
        prompt: "a still life close-up photo of flowers rings bouquet shoes food cake or decorations with no people",
        event: None,
        face_band: Some((0.0, 0.35)),
    },
];

/// Max evenly-spaced photos averaged per chapter to build its CLIP centroid.
const SAMPLE_PER_SCENE: usize = 32;
/// Minimum raw CLIP cosine similarity to trust an axis prediction.
const MIN_SETTING_SIM: f32 = 0.145;
const MIN_SUBJECT_SIM: f32 = 0.145;

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn l2_normalise(v: &mut [f32]) -> bool {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm <= 1e-6 || !norm.is_finite() {
        return false;
    }
    for x in v.iter_mut() {
        *x /= norm;
    }
    true
}

struct SceneSummaryVec {
    centroid: Vec<f32>,
    avg_faces: f32,
}

fn scene_centroid(
    scene: &Scene,
    analyses: &HashMap<String, AnalysisRow>,
    dim: usize,
    use_search_embedding: bool,
) -> Option<SceneSummaryVec> {
    let n = scene.photo_ids.len();
    if n == 0 {
        return None;
    }
    let step = (n / SAMPLE_PER_SCENE).max(1);
    let mut sum = vec![0.0f32; dim];
    let mut emb_count = 0u32;
    let mut face_total = 0u32;
    let mut face_samples = 0u32;

    for pid in scene.photo_ids.iter().step_by(step).take(SAMPLE_PER_SCENE) {
        let Some(row) = analyses.get(pid) else { continue };
        face_total += row.faces.len() as u32;
        face_samples += 1;
        let emb = if use_search_embedding {
            row.search_embedding.as_deref()
        } else {
            row.embedding.as_deref()
        };
        if let Some(e) = emb {
            if e.len() == dim {
                for (acc, &val) in sum.iter_mut().zip(e) {
                    *acc += val;
                }
                emb_count += 1;
            }
        }
    }
    if emb_count == 0 || !l2_normalise(&mut sum) {
        return None;
    }
    let avg_faces = if face_samples > 0 { face_total as f32 / face_samples as f32 } else { 0.0 };
    Some(SceneSummaryVec { centroid: sum, avg_faces })
}

/// Composes a concise, natural label from an optional Setting and Subject axis match.
fn compose_label(setting: Option<usize>, subject: Option<usize>, is_ko: bool) -> Option<String> {
    let set_def = setting.map(|i| &TOPICS[i]);
    let sub_def = subject.map(|i| &TOPICS[i]);

    match (set_def, sub_def) {
        (Some(s), Some(u)) => {
            // Avoid redundant phrasing like "신부대기실 · 신부 독사진" or "돌상 · 소품 · 디테일".
            if s.id == "set_bridal_suite" && u.id == "sub_bride_solo" {
                return Some(if is_ko { s.ko } else { s.en }.to_string());
            }
            if s.id == "set_doljabi" && u.id == "sub_details" {
                return Some(if is_ko { "돌상 · 디테일" } else { "Doljabi Details" }.to_string());
            }
            // Close-up / details shots don't benefit from generic "실내/야외/스튜디오" prefixes.
            if matches!(u.id, "sub_baby_closeup" | "sub_closeup" | "sub_details")
                && matches!(s.id, "set_indoor" | "set_outdoor" | "set_studio")
            {
                return Some(if is_ko { u.ko } else { u.en }.to_string());
            }
            let left = if is_ko { s.ko } else { s.en };
            let right = if is_ko { u.ko } else { u.en };
            Some(format!("{left} · {right}"))
        }
        (Some(s), None) => Some(if is_ko { s.ko } else { s.en }.to_string()),
        (None, Some(u)) => Some(if is_ko { u.ko } else { u.en }.to_string()),
        (None, None) => None,
    }
}

/// Scores every chapter on both Setting and Subject axes, applies gentle scene-relative
/// contrastive debiasing, and composes dynamic content-aware chapter topic labels.
pub fn summarize_scene_topics(
    scenes: &[Scene],
    analyses: &HashMap<String, AnalysisRow>,
    event_type: EventType,
    is_ko: bool,
    topic_embeddings: &[Vec<f32>],
    use_search_embedding: bool,
) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    let Some(dim) = topic_embeddings.first().map(Vec::len) else {
        return out;
    };
    if topic_embeddings.len() != TOPICS.len() || dim == 0 || scenes.is_empty() {
        return out;
    }

    let summaries: Vec<Option<SceneSummaryVec>> = scenes
        .iter()
        .map(|s| scene_centroid(s, analyses, dim, use_search_embedding))
        .collect();
    let valid_count = summaries.iter().filter(|s| s.is_some()).count();
    if valid_count == 0 {
        return out;
    }

    // Score [scene][topic] with gentle face-band & event-type priors.
    let mut raw_scores: Vec<Option<Vec<f32>>> = Vec::with_capacity(scenes.len());
    let mut topic_means = vec![0.0f32; TOPICS.len()];

    for summary in &summaries {
        let Some(sv) = summary else {
            raw_scores.push(None);
            continue;
        };
        let mut row = Vec::with_capacity(TOPICS.len());
        for (ti, def) in TOPICS.iter().enumerate() {
            let mut s = dot(&sv.centroid, &topic_embeddings[ti]);
            if let Some((lo, hi)) = def.face_band {
                if sv.avg_faces >= lo && sv.avg_faces <= hi {
                    s += 0.010;
                } else if sv.avg_faces < lo - 0.8 || sv.avg_faces > hi + 2.0 {
                    s -= 0.018;
                }
            }
            if let Some(ev) = def.event {
                if ev == event_type {
                    s += 0.008;
                } else if event_type != EventType::General {
                    s -= 0.018;
                }
            }
            topic_means[ti] += s;
            row.push(s);
        }
        raw_scores.push(Some(row));
    }

    if valid_count >= 2 {
        for m in &mut topic_means {
            *m /= valid_count as f32;
        }
    }

    // Rank top Setting and Subject candidates per scene, encouraging distinct composed pairs.
    let mut composed: Vec<(u32, String)> = Vec::new();
    let mut pair_counts: HashMap<(Option<usize>, Option<usize>), u32> = HashMap::new();
    let mut label_totals: HashMap<String, u32> = HashMap::new();

    for (si, scene) in scenes.iter().enumerate() {
        let Some(row) = &raw_scores[si] else { continue };

        let mut settings: Vec<(usize, f32)> = Vec::new();
        let mut subjects: Vec<(usize, f32)> = Vec::new();
        for (ti, &raw) in row.iter().enumerate() {
            let def = &TOPICS[ti];
            let contrasted = if valid_count >= 2 { raw - 0.30 * topic_means[ti] } else { raw };
            match def.axis {
                TopicAxis::Setting if raw >= MIN_SETTING_SIM => settings.push((ti, contrasted)),
                TopicAxis::Subject if raw >= MIN_SUBJECT_SIM => subjects.push((ti, contrasted)),
                _ => {}
            }
        }
        settings.sort_by(|a, b| b.1.total_cmp(&a.1));
        subjects.sort_by(|a, b| b.1.total_cmp(&a.1));

        // Consider top-2 setting × top-2 subject pairs so repeated combinations gracefully
        // switch to a close secondary descriptor when available.
        let set_opts: Vec<Option<usize>> = if settings.is_empty() {
            vec![None]
        } else {
            settings.iter().take(2).map(|(i, _)| Some(*i)).collect()
        };
        let sub_opts: Vec<Option<usize>> = if subjects.is_empty() {
            vec![None]
        } else {
            subjects.iter().take(2).map(|(i, _)| Some(*i)).collect()
        };

        let mut best_pair = (None, None);
        let mut best_score = f32::NEG_INFINITY;
        for &so in &set_opts {
            let s_val = so.and_then(|idx| settings.iter().find(|(i, _)| *i == idx).map(|(_, v)| *v)).unwrap_or(0.0);
            for &uo in &sub_opts {
                if so.is_none() && uo.is_none() {
                    continue;
                }
                let u_val = uo.and_then(|idx| subjects.iter().find(|(i, _)| *i == idx).map(|(_, v)| *v)).unwrap_or(0.0);
                let dup_pen = *pair_counts.get(&(so, uo)).unwrap_or(&0) as f32 * 0.022;
                let total = s_val + u_val - dup_pen;
                if total > best_score {
                    best_score = total;
                    best_pair = (so, uo);
                }
            }
        }

        if let Some(label) = compose_label(best_pair.0, best_pair.1, is_ko) {
            *pair_counts.entry(best_pair).or_default() += 1;
            *label_totals.entry(label.clone()).or_default() += 1;
            composed.push((scene.id, label));
        }
    }

    // Number genuinely repeated scenes cleanly ("한옥 실내 · 부모와 아기 1", "2").
    let mut seen_seq: HashMap<String, u32> = HashMap::new();
    for (scene_id, base) in composed {
        let total = *label_totals.get(&base).unwrap_or(&1);
        let final_label = if total > 1 {
            let seq = seen_seq.entry(base.clone()).or_default();
            *seq += 1;
            format!("{base} {seq}")
        } else {
            base
        };
        out.insert(scene_id, final_label);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn multi_hot(dim: usize, indices: &[usize]) -> Vec<f32> {
        let mut v = vec![0.0f32; dim];
        let val = 1.0 / (indices.len().max(1) as f32).sqrt();
        for &i in indices {
            v[i % dim] = val;
        }
        v
    }

    fn analysis_row(id: &str, emb: Vec<f32>, faces: usize) -> AnalysisRow {
        AnalysisRow {
            photo_id: id.into(),
            file_size: 100,
            file_mtime: 1,
            models: "test".into(),
            exif: None,
            metrics: None,
            faces: (0..faces)
                .map(|_| cull_types::FaceObservation {
                    bbox: cull_types::NormRect { x: 0.2, y: 0.2, w: 0.2, h: 0.2 },
                    confidence: 0.99,
                    landmarks: [cull_types::NormPoint { x: 0.3, y: 0.3 }; 5],
                    right_eye_open: Some(0.9),
                    left_eye_open: Some(0.9),
                    sharpness: Some(0.9),
                    area_ratio: 0.04,
                    mesh_presence: Some(0.95),
                    pose: None,
                    expression: None,
                    body_hash: None,
                    skin_luma: None,
                    skin_clipped: None,
                })
                .collect(),
            aesthetic: None,
            embedding: Some(emb),
            search_embedding: None,
            subject: None,
            thumb_path: None,
            error: None,
            duration_ms: 1,
            analyzed_at: 1,
        }
    }

    fn idx(id: &str) -> usize {
        TOPICS.iter().position(|t| t.id == id).unwrap()
    }

    #[test]
    fn composes_setting_and_subject_axes_dynamically() {
        let dim = TOPICS.len();
        let topic_embs: Vec<Vec<f32>> = (0..dim).map(|i| multi_hot(dim, &[i])).collect();

        let scenes = vec![
            Scene { id: 1, start_ms: None, end_ms: None, photo_ids: vec!["p1".into()], label: None },
            Scene { id: 2, start_ms: None, end_ms: None, photo_ids: vec!["p2".into()], label: None },
            Scene { id: 3, start_ms: None, end_ms: None, photo_ids: vec!["p3".into()], label: None },
        ];
        let mut analyses = HashMap::new();
        analyses.insert("p1".into(), analysis_row("p1", multi_hot(dim, &[idx("set_hanok_gate"), idx("sub_parents_baby")]), 3));
        analyses.insert("p2".into(), analysis_row("p2", multi_hot(dim, &[idx("set_hanok_room"), idx("sub_baby_solo")]), 1));
        analyses.insert("p3".into(), analysis_row("p3", multi_hot(dim, &[idx("set_beach"), idx("sub_couple")]), 2));

        let labels = summarize_scene_topics(&scenes, &analyses, EventType::General, true, &topic_embs, false);
        assert_eq!(labels.get(&1).map(String::as_str), Some("한옥 대문 · 부모와 아기"));
        assert_eq!(labels.get(&2).map(String::as_str), Some("한옥 실내 · 아기 독사진"));
        assert_eq!(labels.get(&3).map(String::as_str), Some("해변 · 커플"));
    }

    #[test]
    fn avoids_redundant_prefix_on_closeup_or_bridal_suite() {
        assert_eq!(compose_label(Some(idx("set_bridal_suite")), Some(idx("sub_bride_solo")), true).as_deref(), Some("신부대기실"));
        assert_eq!(compose_label(Some(idx("set_indoor")), Some(idx("sub_baby_closeup")), true).as_deref(), Some("아기 클로즈업"));
    }

    #[test]
    fn numbers_genuinely_repeated_combinations_cleanly() {
        let dim = TOPICS.len();
        let topic_embs: Vec<Vec<f32>> = (0..dim).map(|i| multi_hot(dim, &[i])).collect();
        let vec = multi_hot(dim, &[idx("set_hanok_room"), idx("sub_parents_baby")]);

        let scenes = vec![
            Scene { id: 1, start_ms: None, end_ms: None, photo_ids: vec!["p1".into()], label: None },
            Scene { id: 2, start_ms: None, end_ms: None, photo_ids: vec!["p2".into()], label: None },
        ];
        let mut analyses = HashMap::new();
        analyses.insert("p1".into(), analysis_row("p1", vec.clone(), 3));
        analyses.insert("p2".into(), analysis_row("p2", vec, 3));

        let labels = summarize_scene_topics(&scenes, &analyses, EventType::Doljanchi, true, &topic_embs, false);
        assert_eq!(labels.get(&1).map(String::as_str), Some("한옥 실내 · 부모와 아기 1"));
        assert_eq!(labels.get(&2).map(String::as_str), Some("한옥 실내 · 부모와 아기 2"));
    }
}
