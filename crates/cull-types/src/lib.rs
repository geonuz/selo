//! Conventions: coordinates are in `[0, 1]` on the upright image, origin top-left; scores are in
//! `[0, 1]`; timestamps are Unix milliseconds, capture times being read as UTC (EXIF has no zone).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Jpeg,
    Png,
    Tiff,
    Heif,
    Raw,
}

impl FileKind {
    pub const RAW_EXTENSIONS: &'static [&'static str] = &[
        "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "raf", "dng", "orf", "rw2", "pef", "srw", "3fr", "fff",
        "iiq", "erf", "mef", "mos", "mrw", "x3f", "kdc", "dcr", "rwl",
    ];

    pub fn from_extension(ext: &str) -> Option<FileKind> {
        let ext = ext.to_ascii_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "jpe" => Some(FileKind::Jpeg),
            "png" => Some(FileKind::Png),
            "tif" | "tiff" => Some(FileKind::Tiff),
            "heic" | "heif" | "hif" => Some(FileKind::Heif),
            e if Self::RAW_EXTENSIONS.contains(&e) => Some(FileKind::Raw),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFile {
    pub path: PathBuf,
    pub kind: FileKind,
    pub size: u64,
    pub modified_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoAsset {
    pub id: String,
    pub rel_path: String,
    pub stem: String,
    pub primary: SourceFile,
    pub companions: Vec<SourceFile>,
    pub xmp_sidecar: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExifInfo {
    pub captured_at_ms: Option<i64>,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub camera_serial: Option<String>,
    pub lens: Option<String>,
    pub iso: Option<u32>,
    pub exposure_time_s: Option<f32>,
    pub f_number: Option<f32>,
    pub focal_length_mm: Option<f32>,
    pub orientation: u8,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// -1 = rejected, 0..=5 = stars.
    pub rating: Option<i8>,
    pub gps: Option<GpsPosition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpsPosition {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharpnessMetrics {
    pub global: f32,
    pub peak: f32,
    pub subject: Option<f32>,
    pub motion_blur: f32,
    pub score: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExposureMetrics {
    pub mean_luma: f32,
    pub median_luma: f32,
    pub highlights_clipped: f32,
    pub shadows_clipped: f32,
    pub contrast: f32,
    pub score: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageHashes {
    pub phash: u64,
    pub dhash: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TechnicalMetrics {
    pub sharpness: SharpnessMetrics,
    pub exposure: ExposureMetrics,
    pub hashes: ImageHashes,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceObservation {
    pub bbox: NormRect,
    pub confidence: f32,
    /// Right eye, left eye, nose tip, right then left mouth corner, from the subject's point of view.
    pub landmarks: [NormPoint; 5],
    pub right_eye_open: Option<f32>,
    pub left_eye_open: Option<f32>,
    pub sharpness: Option<f32>,
    pub area_ratio: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh_presence: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose: Option<HeadPose>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<FaceExpression>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin_luma: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin_clipped: Option<f32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadPose {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub mouth_open: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FaceExpression {
    pub eye_blink_right: Option<f32>,
    pub eye_blink_left: Option<f32>,
    pub eye_squint_right: Option<f32>,
    pub eye_squint_left: Option<f32>,
    pub smile: Option<f32>,
    pub jaw_open: Option<f32>,
}

impl FaceObservation {
    pub fn eyes_closed(&self, threshold: f32) -> Option<bool> {
        match (self.right_eye_open, self.left_eye_open) {
            (Some(r), Some(l)) => Some(r < threshold && l < threshold),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubjectKind {
    Person,
    Animal,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SubjectMask {
    pub width: u32,
    pub height: u32,
    pub data: Vec<bool>,
}

impl SubjectMask {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        if self.width == 0 || self.height == 0 || !(x.is_finite() && y.is_finite()) {
            return false;
        }
        let i = ((x * self.width as f32) as u32).min(self.width - 1);
        let j = ((y * self.height as f32) as u32).min(self.height - 1);
        self.data.get((j * self.width + i) as usize).copied().unwrap_or(false)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectObservation {
    pub kind: SubjectKind,
    pub score: f32,
    pub bbox: NormRect,
    pub area_ratio: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sharpness: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ev_over: Option<f32>,
    #[serde(skip)]
    pub mask: Option<SubjectMask>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MlObservations {
    pub faces: Vec<FaceObservation>,
    #[serde(skip)]
    pub embedding: Option<Vec<f32>>,
    #[serde(skip)]
    pub search_embedding: Option<Vec<f32>>,
    pub aesthetic: Option<f32>,
    pub subject: Option<SubjectObservation>,
    pub models: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Precision {
    #[default]
    Standard,
    Maximum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Keep,
    Alternate,
    Maybe,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    Blurry,
    MotionBlur,
    SubjectOutOfFocus,
    EyesClosed,
    Underexposed,
    Overexposed,
    Duplicate,
    ExactDuplicate,
    LowAesthetic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub score: f32,
    pub verdict: Verdict,
    pub reasons: Vec<Reason>,
    pub group_id: Option<u32>,
    pub group_rank: u32,
    pub breakdown: ScoreBreakdown,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreBreakdown {
    pub focus: f32,
    pub exposure: f32,
    pub eyes: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smile: Option<f32>,
    pub aesthetic: Option<f32>,
    pub uniqueness: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GroupKind {
    Burst,
    Similar,
    Exact,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimilarGroup {
    pub id: u32,
    pub kind: GroupKind,
    pub photo_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    pub id: u32,
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
    pub photo_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Sensitivity {
    Strict,
    #[default]
    Balanced,
    Lenient,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CullSettings {
    pub sensitivity: Sensitivity,
    pub detect_blur: bool,
    pub detect_motion_blur: bool,
    pub detect_subject_focus: bool,
    pub artistic_blur: bool,
    pub detect_eyes_closed: bool,
    pub detect_underexposed: bool,
    pub detect_overexposed: bool,
    pub group_similar: bool,
    pub keep_per_group: u8,
    pub detect_exact_duplicates: bool,
    pub group_window_s: f32,
    pub similarity_threshold: f32,
    pub scene_gap_s: f32,
}

impl Default for CullSettings {
    fn default() -> Self {
        CullSettings {
            sensitivity: Sensitivity::Balanced,
            detect_blur: true,
            detect_motion_blur: true,
            detect_subject_focus: true,
            artistic_blur: false,
            detect_eyes_closed: true,
            detect_underexposed: true,
            detect_overexposed: true,
            group_similar: true,
            keep_per_group: 1,
            detect_exact_duplicates: true,
            group_window_s: 45.0,
            similarity_threshold: 0.90,
            scene_gap_s: 15.0 * 60.0,
        }
    }
}

impl CullSettings {
    pub fn checks_sharpness(&self) -> bool {
        self.detect_blur || self.detect_motion_blur || self.detect_subject_focus
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Flag {
    #[default]
    None,
    Pick,
    Alternative,
    Review,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ColorLabel {
    #[default]
    None,
    Red,
    Yellow,
    Green,
    Blue,
    Purple,
}

/// Lightroom Classic only colours a label whose text is a name of its own language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum LabelLanguage {
    #[default]
    En,
    Ko,
    Fr,
    Es,
    De,
    It,
    Pt,
    Nl,
    Pl,
    Sv,
}

impl LabelLanguage {
    pub const ALL: [LabelLanguage; 10] = [
        LabelLanguage::En,
        LabelLanguage::Ko,
        LabelLanguage::Fr,
        LabelLanguage::Es,
        LabelLanguage::De,
        LabelLanguage::It,
        LabelLanguage::Pt,
        LabelLanguage::Nl,
        LabelLanguage::Pl,
        LabelLanguage::Sv,
    ];

    pub fn from_code(code: &str) -> Option<LabelLanguage> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    pub fn code(self) -> &'static str {
        match self {
            LabelLanguage::En => "en",
            LabelLanguage::Ko => "ko",
            LabelLanguage::Fr => "fr",
            LabelLanguage::Es => "es",
            LabelLanguage::De => "de",
            LabelLanguage::It => "it",
            LabelLanguage::Pt => "pt",
            LabelLanguage::Nl => "nl",
            LabelLanguage::Pl => "pl",
            LabelLanguage::Sv => "sv",
        }
    }

    pub fn names(self) -> [&'static str; 5] {
        match self {
            LabelLanguage::En => ["Red", "Yellow", "Green", "Blue", "Purple"],
            LabelLanguage::Ko => ["빨강", "노랑", "초록", "파랑", "보라"],
            LabelLanguage::Fr => ["Rouge", "Jaune", "Vert", "Bleu", "Violet"],
            LabelLanguage::Es => ["Rojo", "Amarillo", "Verde", "Azul", "Morado"],
            LabelLanguage::De => ["Rot", "Gelb", "Grün", "Blau", "Lila"],
            LabelLanguage::It => ["Rosso", "Giallo", "Verde", "Blu", "Viola"],
            LabelLanguage::Pt => ["Vermelho", "Amarelo", "Verde", "Azul", "Roxo"],
            LabelLanguage::Nl => ["Rood", "Geel", "Groen", "Blauw", "Paars"],
            LabelLanguage::Pl => ["Czerwony", "Żółty", "Zielony", "Niebieski", "Fioletowy"],
            LabelLanguage::Sv => ["Röd", "Gul", "Grön", "Blå", "Lila"],
        }
    }
}

impl ColorLabel {
    pub const COLORS: [ColorLabel; 5] =
        [ColorLabel::Red, ColorLabel::Yellow, ColorLabel::Green, ColorLabel::Blue, ColorLabel::Purple];

    fn index(self) -> Option<usize> {
        Self::COLORS.iter().position(|&c| c == self)
    }

    pub fn id(self) -> Option<&'static str> {
        self.index().map(|i| ["red", "yellow", "green", "blue", "purple"][i])
    }

    pub fn name_in(self, language: LabelLanguage) -> Option<&'static str> {
        self.index().map(|i| language.names()[i])
    }

    pub fn from_name(text: &str) -> Option<ColorLabel> {
        let text = text.trim().to_lowercase();
        if text.is_empty() {
            return None;
        }
        Self::COLORS.into_iter().find(|c| {
            c.id() == Some(text.as_str())
                || LabelLanguage::ALL.iter().any(|&l| c.name_in(l).is_some_and(|n| n.to_lowercase() == text))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum EventType {
    #[default]
    General,
    Wedding,
    Doljanchi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SelectionStage {
    #[default]
    None,
    Shortlist,
    Final,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Vote {
    #[default]
    None,
    Pick,
    Veto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserMark {
    pub flag: Flag,
    pub rating: u8,
    pub label: ColorLabel,
    #[serde(default)]
    pub stage: SelectionStage,
    #[serde(default)]
    pub retouch_note: String,
    #[serde(default)]
    pub vote_a: Vote,
    #[serde(default)]
    pub vote_b: Vote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FinalDecision {
    Selected,
    Alternative,
    ToReview,
    Rejected,
}

pub fn final_decision(ai: Option<Verdict>, mark: &UserMark) -> FinalDecision {
    match mark.flag {
        Flag::Pick => FinalDecision::Selected,
        Flag::Alternative => FinalDecision::Alternative,
        Flag::Review => FinalDecision::ToReview,
        Flag::Reject => FinalDecision::Rejected,
        Flag::None => match ai {
            Some(Verdict::Keep) => FinalDecision::Selected,
            Some(Verdict::Alternate) => FinalDecision::Alternative,
            Some(Verdict::Reject) => FinalDecision::Rejected,
            Some(Verdict::Maybe) | None => FinalDecision::ToReview,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Scanning,
    Loading,
    Analyzing,
    Grouping,
    Done,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: Stage,
    pub done: u32,
    pub total: u32,
    pub current: Option<String>,
    pub photos_per_second: f32,
    pub eta_ms: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions() {
        assert_eq!(FileKind::from_extension("CR3"), Some(FileKind::Raw));
        assert_eq!(FileKind::from_extension("jpeg"), Some(FileKind::Jpeg));
        assert_eq!(FileKind::from_extension("xmp"), None);
    }

    #[test]
    fn user_flag_wins() {
        let pick = UserMark { flag: Flag::Pick, ..Default::default() };
        assert_eq!(final_decision(Some(Verdict::Reject), &pick), FinalDecision::Selected);
        let alt = UserMark { flag: Flag::Alternative, ..Default::default() };
        assert_eq!(final_decision(Some(Verdict::Keep), &alt), FinalDecision::Alternative);
        let rev = UserMark { flag: Flag::Review, ..Default::default() };
        assert_eq!(final_decision(Some(Verdict::Reject), &rev), FinalDecision::ToReview);
        let none = UserMark::default();
        assert_eq!(final_decision(Some(Verdict::Maybe), &none), FinalDecision::ToReview);
    }

    #[test]
    fn camel_case() {
        let s = serde_json::to_string(&Reason::SubjectOutOfFocus).unwrap();
        assert_eq!(s, "\"subjectOutOfFocus\"");
    }

    #[test]
    fn label_names_in_every_language() {
        assert_eq!(ColorLabel::Green.name_in(LabelLanguage::En), Some("Green"));
        assert_eq!(ColorLabel::Red.name_in(LabelLanguage::Fr), Some("Rouge"));
        assert_eq!(ColorLabel::Purple.name_in(LabelLanguage::De), Some("Lila"));
        assert_eq!(ColorLabel::None.name_in(LabelLanguage::It), None);
        assert_eq!(ColorLabel::Blue.id(), Some("blue"));
        for language in LabelLanguage::ALL {
            for color in ColorLabel::COLORS {
                let name = color.name_in(language).unwrap();
                assert_eq!(ColorLabel::from_name(name), Some(color), "{language:?} {name}");
                assert_eq!(ColorLabel::from_name(&format!(" {} ", name.to_uppercase())), Some(color));
            }
            assert_eq!(LabelLanguage::from_code(language.code()), Some(language));
            let json = serde_json::to_string(&language).unwrap();
            assert_eq!(json, format!("\"{}\"", language.code()));
        }
        assert_eq!(ColorLabel::from_name("purple"), Some(ColorLabel::Purple));
        assert_eq!(ColorLabel::from_name("Client pick"), None);
        assert_eq!(ColorLabel::from_name(""), None);
        assert_eq!(LabelLanguage::from_code("ja"), None);
    }

    #[test]
    fn settings_round_trip() {
        let s =
            CullSettings { artistic_blur: true, detect_overexposed: false, keep_per_group: 3, ..Default::default() };
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["artisticBlur"], true);
        assert_eq!(json["detectExactDuplicates"], true);
        assert!(json.get("detectExposure").is_none());
        assert_eq!(serde_json::from_value::<CullSettings>(json).unwrap(), s);
    }
}
