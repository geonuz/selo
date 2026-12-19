//! UI-facing JSON views. They mirror `src/lib/contract.ts` field for field:
//! change both together.

use cull_types::{
    Assessment, ColorLabel, CullSettings, EventType, FileKind, FinalDecision, LabelLanguage, NormRect, Precision,
    Reason, Scene, SelectionStage, SimilarGroup, UserMark, Vote,
};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

/// Deserializes a JSON field that distinguishes between absent (`None`),
/// explicit `null` (`Some(None)`), and a value (`Some(Some(v))`).
fn deserialize_double_option<'de, T, D>(deserializer: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FaceView {
    pub bbox: NormRect,
    pub confidence: f32,
    pub right_eye_open: Option<f32>,
    pub left_eye_open: Option<f32>,
    pub eyes_closed: Option<bool>,
    pub sharpness: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smile: Option<f32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExifSummary {
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub iso: Option<u32>,
    pub shutter: Option<String>,
    pub aperture: Option<f32>,
    pub focal_length: Option<f32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PhotoStatus {
    Pending,
    Analyzed,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhotoView {
    pub id: String,
    pub rel_path: String,
    pub file_name: String,
    pub kind: FileKind,
    pub has_raw: bool,
    pub has_jpeg: bool,
    pub size_bytes: u64,
    pub captured_at: Option<i64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub exif: ExifSummary,
    pub thumb_url: Option<String>,
    pub status: PhotoStatus,
    pub error: Option<String>,
    pub assessment: Option<Assessment>,
    pub faces: Vec<FaceView>,
    pub mark: UserMark,
    pub decision: FinalDecision,
    pub scene_id: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DecisionCounts {
    pub selected: u32,
    #[serde(default)]
    pub alternative: u32,
    pub to_review: u32,
    pub rejected: u32,
}

impl DecisionCounts {
    pub fn add(&mut self, d: FinalDecision) {
        match d {
            FinalDecision::Selected => self.selected += 1,
            FinalDecision::Alternative => self.alternative += 1,
            FinalDecision::ToReview => self.to_review += 1,
            FinalDecision::Rejected => self.rejected += 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub photo_count: u32,
    #[serde(default)]
    pub analyzed_count: u32,
    pub raw_count: u32,
    pub created_at: i64,
    pub last_opened_at: i64,
    pub analyzed_at: Option<i64>,
    pub cover_thumb_url: Option<String>,
    pub counts: DecisionCounts,
    pub settings: CullSettings,
    /// Precision of the last analysis, `None` before the first one.
    pub precision: Option<Precision>,
    /// Target number of photos to deliver/retouch (e.g. 50, 60, 80). `None` = no quota.
    #[serde(default)]
    pub target_count: Option<u32>,
    /// Optional backup/reserve picks count beyond the target quota.
    #[serde(default)]
    pub reserve_count: u32,
    /// Event preset (`general`, `wedding`, `doljanchi`).
    #[serde(default)]
    pub event_type: EventType,
    /// Custom display name for Reviewer A (empty = localized preset default).
    #[serde(default)]
    pub reviewer_a: String,
    /// Custom display name for Reviewer B (empty = localized preset default).
    #[serde(default)]
    pub reviewer_b: String,
    /// Custom scene/chapter labels keyed by scene id.
    #[serde(default)]
    pub scene_labels: BTreeMap<u32, String>,
}

/// Partial update of project-level selection goal / event metadata.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMetaPatch {
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub target_count: Option<Option<u32>>,
    pub reserve_count: Option<u32>,
    pub event_type: Option<EventType>,
    #[serde(default)]
    pub reviewer_a: Option<String>,
    #[serde(default)]
    pub reviewer_b: Option<String>,
    #[serde(default)]
    pub scene_labels: Option<BTreeMap<u32, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectData {
    pub project: ProjectSummary,
    pub photos: Vec<PhotoView>,
    pub groups: Vec<SimilarGroup>,
    pub scenes: Vec<Scene>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisSummary {
    pub project_id: String,
    pub analyzed: u32,
    pub failed: u32,
    pub duration_ms: u64,
    pub counts: DecisionCounts,
    pub reasons: BTreeMap<String, u32>,
    pub groups: u32,
    /// Precision actually used (Standard when the Maximum pack was not
    /// ready).
    pub precision: Precision,
}

pub fn reason_key(r: Reason) -> String {
    serde_json::to_value(r).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub photo_id: String,
    pub score: f32,
}

/// Partial update of a [`UserMark`] (`setMarks` patch).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarkPatch {
    pub flag: Option<cull_types::Flag>,
    pub rating: Option<u8>,
    pub label: Option<ColorLabel>,
    #[serde(default)]
    pub stage: Option<SelectionStage>,
    #[serde(default)]
    pub retouch_note: Option<String>,
    #[serde(default)]
    pub vote_a: Option<Vote>,
    #[serde(default)]
    pub vote_b: Option<Vote>,
}

impl MarkPatch {
    pub fn apply(&self, mark: &mut UserMark) {
        if let Some(f) = self.flag {
            mark.flag = f;
            // Rejecting a photo clears any shortlist/final stage unless stage is explicitly set.
            if f == cull_types::Flag::Reject && self.stage.is_none() {
                mark.stage = SelectionStage::None;
            }
        }
        if let Some(r) = self.rating {
            mark.rating = r.min(5);
        }
        if let Some(l) = self.label {
            mark.label = l;
        }
        if let Some(s) = self.stage {
            mark.stage = s;
        }
        if let Some(ref note) = self.retouch_note {
            mark.retouch_note = note.trim().to_string();
        }
        if let Some(v) = self.vote_a {
            mark.vote_a = v;
        }
        if let Some(v) = self.vote_b {
            mark.vote_b = v;
        }
    }
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PerDecision<T> {
    pub selected: T,
    pub to_review: T,
    pub rejected: T,
}

impl<T: Copy> PerDecision<T> {
    pub fn get(&self, d: FinalDecision) -> T {
        match d {
            FinalDecision::Selected => self.selected,
            FinalDecision::Alternative | FinalDecision::ToReview => self.to_review,
            FinalDecision::Rejected => self.rejected,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct XmpExportOptions {
    pub enabled: bool,
    pub rating: PerDecision<i8>,
    pub label: PerDecision<ColorLabel>,
    /// Language of the colour names in `xmp:Label`: Lightroom's, so that
    /// they match its Color Label Set. Absent (options of the first
    /// versions): the app language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_language: Option<LabelLanguage>,
    pub keep_user_marks: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CopySelectedOptions {
    pub enabled: bool,
    pub destination: Option<String>,
    pub include_raw: bool,
    pub include_jpeg: bool,
    pub keep_structure: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MoveRejectedOptions {
    pub enabled: bool,
    pub folder_name: String,
}

/// Which subset of photos to export for studio delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportScope {
    /// All selected photos (`FinalDecision::Selected`).
    #[default]
    Selected,
    /// Final picks plus candidate/alternative picks (`Selected` | `Alternative`).
    SelectedAndAlternative,
    /// Legacy alias: only photos promoted to the `Final` stage.
    FinalOnly,
    /// Legacy alias: photos in either `Shortlist` or `Final`.
    ShortlistAndFinal,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ZipSelectedOptions {
    pub enabled: bool,
    /// Optional destination folder; defaults to the project root.
    pub destination: Option<String>,
    #[serde(default = "default_true")]
    pub include_raw: bool,
    #[serde(default = "default_true")]
    pub include_jpeg: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub xmp: XmpExportOptions,
    pub copy_selected: CopySelectedOptions,
    pub move_rejected: MoveRejectedOptions,
    pub file_list: bool,
    /// Which photos to include in delivery exports (list, CSV, contact sheet, copy, ZIP).
    #[serde(default)]
    pub scope: ExportScope,
    /// Write UTF-8 BOM CSV with filenames, stage, rating, and retouching notes.
    #[serde(default)]
    pub retouch_csv: bool,
    /// Write self-contained printable HTML contact sheet with thumbnails & retouching notes.
    #[serde(default)]
    pub contact_sheet: bool,
    /// Package selected photos into a ZIP archive (zero-compression STORED for speed).
    #[serde(default)]
    pub zip_selected: ZipSelectedOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportError {
    pub photo_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub xmp_written: u32,
    pub copied: u32,
    pub moved: u32,
    pub file_list_path: Option<String>,
    #[serde(default)]
    pub csv_path: Option<String>,
    #[serde(default)]
    pub contact_sheet_path: Option<String>,
    #[serde(default)]
    pub zip_path: Option<String>,
    pub errors: Vec<ExportError>,
}

/// Format an exposure time the way photographers read it.
pub fn format_shutter(seconds: f32) -> Option<String> {
    if !(seconds.is_finite() && seconds > 0.0) {
        return None;
    }
    if seconds >= 0.3 {
        let rounded = (seconds * 10.0).round() / 10.0;
        if (rounded - rounded.round()).abs() < f32::EPSILON {
            Some(format!("{}\"", rounded.round() as u32))
        } else {
            Some(format!("{rounded}\""))
        }
    } else {
        Some(format!("1/{}", (1.0 / seconds).round() as u32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutter_formatting() {
        assert_eq!(format_shutter(0.004).as_deref(), Some("1/250"));
        assert_eq!(format_shutter(2.0).as_deref(), Some("2\""));
        assert_eq!(format_shutter(0.5).as_deref(), Some("0.5\""));
        assert_eq!(format_shutter(0.0), None);
    }

    #[test]
    fn mark_patch() {
        let mut m = UserMark::default();
        MarkPatch { rating: Some(9), vote_a: Some(Vote::Pick), vote_b: Some(Vote::Veto), ..Default::default() }
            .apply(&mut m);
        assert_eq!(m.rating, 5);
        assert_eq!(m.vote_a, Vote::Pick);
        assert_eq!(m.vote_b, Vote::Veto);
    }

    #[test]
    fn project_meta_patch_json_deserializes_scene_labels_and_reviewers() {
        let raw = r#"{
            "targetCount": 60,
            "reserveCount": 5,
            "eventType": "wedding",
            "reviewerA": "민지",
            "reviewerB": "준호",
            "sceneLabels": { "1": "신부대기실", "2": "" }
        }"#;
        let patch: ProjectMetaPatch = serde_json::from_str(raw).unwrap();
        assert_eq!(patch.target_count, Some(Some(60)));
        assert_eq!(patch.reserve_count, Some(5));
        assert_eq!(patch.event_type, Some(EventType::Wedding));
        assert_eq!(patch.reviewer_a.as_deref(), Some("민지"));
        assert_eq!(patch.reviewer_b.as_deref(), Some("준호"));
        let labels = patch.scene_labels.unwrap();
        assert_eq!(labels.get(&1).map(String::as_str), Some("신부대기실"));
        assert_eq!(labels.get(&2).map(String::as_str), Some(""));
    }
}
