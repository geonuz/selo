//! Pelli Instant engine.
//!
//! Owns the library (SQLite), the preview cache, the analysis pipeline and
//! the decisions. Hosts (the Tauri desktop shell, the `pelli-cull` CLI and its
//! HTTP dev bridge) call [`Engine`] methods — one per command of
//! `src/lib/contract.ts` — and receive events through an [`EventSink`].
//!
//! Threading: every method is blocking and thread-safe; long jobs (analysis,
//! upload) run on their own threads and report through events.
//!
//! # Free, unlimited, no account
//!
//! Everything runs on the photographer's computer, and sorting needs no
//! account and counts nothing. **Pelli Instant Plus** ([`plus`]: a licence
//! bought for this device, or a Pelli Pro/Ultra account) unlocks the Maximum
//! pack ([`modelpack`]), AI search and the detailed statistics ([`stats`]),
//! computed on this computer like everything else. The optional Pelli account
//! ([`account`]) also sends photos to a Pelli gallery ([`upload`]).
//! Anonymous usage statistics go to Pelli unless turned off ([`telemetry`]).
//!
//! The hosts call [`Engine::start_services`] once the engine is open
//! (telemetry, the daily licence check); the CLI's batch analysis does not,
//! so it never talks to Pelli.
//!
//! A release build talks to the Pelli chosen when it was compiled
//! (`PELLI_API_URL`, default `https://app.pelli.io`) and ignores
//! `PELLI_API_URL` at run time; only debug builds (`pnpm tauri dev`, `pnpm
//! app:fake-pelli`) can be pointed at another Pelli, such as
//! `scripts/fake-pelli.mjs`, without rebuilding ([`pelli::api_url`]).

pub mod account;
pub mod commands;
pub mod export;
pub mod modelpack;
pub mod pelli;
pub mod pipeline;
pub mod plus;
pub mod query;
pub mod redact;
pub mod settings;
pub mod stats;
pub mod store;
pub mod system;
pub mod telemetry;
#[cfg(test)]
mod testing;
pub mod topics;
pub mod upload;
mod uploader;
pub mod view;

use crate::pipeline::AnalysisJob;
use crate::store::{AnalysisRow, CachedSummary, ProjectRow, Store};
use crate::view::*;
use cull_types::{final_decision, Assessment, CullSettings, ExifInfo, FileKind, PhotoAsset, Scene, SimilarGroup, UserMark};
use parking_lot::{Condvar, Mutex, RwLock};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

pub use cull_analysis;
pub use cull_decode;
pub use cull_ml;
pub use cull_types;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("i/o error on {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Decode(#[from] cull_decode::DecodeError),
    #[error("{0}")]
    Analysis(#[from] cull_analysis::AnalysisError),
    #[error("{0}")]
    Ml(#[from] cull_ml::MlError),
    #[error("project not found: {0}")]
    ProjectNotFound(String),
    #[error("photo not found: {0}")]
    PhotoNotFound(String),
    #[error("folder not found: {0}")]
    FolderNotFound(String),
    #[error("an analysis is already running for this project")]
    AlreadyRunning,
    #[error("no supported photo in this folder")]
    NoPhotos,
    #[error("cancelled")]
    Cancelled,
    #[error("natural-language search needs the CLIP models")]
    SearchUnavailable,
    /// AI search and the Maximum pack need Pelli Instant Plus.
    #[error("this needs Pelli Instant Plus")]
    PlusRequired,
    /// Not enough free disk space for the Maximum pack.
    #[error("not enough disk space: {needed} bytes needed, {free} free")]
    DiskFull { needed: u64, free: u64 },
    /// Pelli API error (snake_case code from Pelli, or one of the engine's
    /// own: `network`, `bad_response`, `signed_out`…).
    #[error("{code}: {message}")]
    Remote { code: String, message: String },
}

impl EngineError {
    pub fn io(path: &Path, source: std::io::Error) -> Self {
        EngineError::Io { path: path.display().to_string(), source }
    }

    /// Stable machine code for the UI (`ErrorCode` in the contract).
    pub fn code(&self) -> &str {
        use std::io::ErrorKind;
        fn io_code(e: &std::io::Error) -> &'static str {
            match e.kind() {
                ErrorKind::PermissionDenied => "permissionDenied",
                ErrorKind::NotFound => "notFound",
                // A full disk (or a full quota) anywhere: previews, the
                // library, an export, a download. The window says so.
                ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "diskFull",
                _ => "internal",
            }
        }
        match self {
            EngineError::Io { source, .. } => io_code(source),
            EngineError::Decode(cull_decode::DecodeError::Io { source, .. }) => io_code(source),
            EngineError::Decode(_) => "internal",
            EngineError::Db(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::DiskFull => {
                "diskFull"
            }
            EngineError::Db(_) | EngineError::Json(_) | EngineError::Analysis(_) => "internal",
            EngineError::Ml(cull_ml::MlError::MissingModel(_)) | EngineError::Ml(cull_ml::MlError::Checksum(_)) => {
                "modelsMissing"
            }
            EngineError::Ml(_) => "internal",
            EngineError::ProjectNotFound(_) | EngineError::PhotoNotFound(_) | EngineError::FolderNotFound(_) => {
                "notFound"
            }
            EngineError::NoPhotos => "noPhotos",
            EngineError::AlreadyRunning => "alreadyRunning",
            EngineError::SearchUnavailable => "modelsMissing",
            EngineError::Cancelled => "cancelled",
            EngineError::PlusRequired => "plusRequired",
            EngineError::DiskFull { .. } => "diskFull",
            EngineError::Remote { code, .. } => match code.as_str() {
                "network" => "offline",
                "unauthorized" | "missing_token" | "invalid_token" | "account_unavailable" | "signed_out" => {
                    "unauthorized"
                }
                other => other,
            },
        }
    }
}

pub type Result<T> = std::result::Result<T, EngineError>;

// ---------------------------------------------------------------------------
// Host integration
// ---------------------------------------------------------------------------

/// Receives engine events (names and payloads of `CullEvents` in the
/// contract). Implementations must be cheap and non-blocking.
pub trait EventSink: Send + Sync {
    fn emit(&self, event: &str, payload: serde_json::Value);
}

/// Sink that drops everything (CLI batch mode, tests).
pub struct NullSink;
impl EventSink for NullSink {
    fn emit(&self, _: &str, _: serde_json::Value) {}
}

/// Turns a cache/original file path into a URL the UI can load
/// (Tauri asset protocol, HTTP bridge…).
pub type UrlMapper = Arc<dyn Fn(&Path) -> String + Send + Sync>;

pub struct EngineConfig {
    /// Library database and settings.
    pub data_dir: PathBuf,
    /// Thumbnails and previews (safe to delete).
    pub cache_dir: PathBuf,
    /// ONNX models (see `models/manifest.json`).
    pub models_dir: PathBuf,
    /// Folder of the optional Maximum pack; `None` = `<data_dir>/models/maximum`
    /// (the CLI points it at a prepared folder for benchmarks).
    pub pack_dir: Option<PathBuf>,
    pub url_mapper: UrlMapper,
    pub events: Arc<dyn EventSink>,
    /// Keeps the Pelli access token (OS keychain on desktop). `None` = the
    /// local library.
    pub secrets: Option<Arc<dyn account::SecretStore>>,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn sha1_hex(s: &str) -> String {
    sha1_smol::Sha1::from(s).digest().to_string()
}

/// "NIKON CORPORATION" + "NIKON D750" → "NIKON D750"; "Canon" + "Canon EOS R5"
/// → "Canon EOS R5"; "SONY" + "ILCE-7M3" → "SONY ILCE-7M3".
pub fn camera_name(make: Option<&str>, model: Option<&str>) -> Option<String> {
    let make = make.map(str::trim).filter(|s| !s.is_empty());
    let model = model.map(str::trim).filter(|s| !s.is_empty());
    match (make, model) {
        (Some(make), Some(model)) => {
            let brand = make.split_whitespace().next().unwrap_or(make);
            if model.to_lowercase().starts_with(&brand.to_lowercase()) {
                Some(model.to_string())
            } else {
                Some(format!("{brand} {model}"))
            }
        }
        (None, Some(model)) => Some(model.to_string()),
        (Some(make), None) => Some(make.to_string()),
        (None, None) => None,
    }
}

/// Thumbnail long edge (grid cards up to ~360 px wide on Retina).
pub const THUMB_EDGE: u32 = 480;
/// Minimum long edge decoded for the analysis.
pub const ANALYSIS_EDGE: u32 = 1440;

/// Attaches user-defined custom chapter labels to time-split scenes.
/// Event-type default presets are resolved in the UI so switching event type
/// or app language updates unlabeled chapters immediately.
#[cfg(test)]
pub(crate) fn apply_scene_labels(
    scenes: &[Scene],
    custom: &std::collections::BTreeMap<u32, String>,
) -> Vec<Scene> {
    scenes
        .iter()
        .map(|s| {
            let mut out = s.clone();
            out.label = custom.get(&s.id).filter(|v| !v.trim().is_empty()).cloned();
            out
        })
        .collect()
}

// ---------------------------------------------------------------------------
// In-memory state of an open project
// ---------------------------------------------------------------------------

/// SHA-256 (hex) of bytes, for tests.
#[cfg(test)]
pub(crate) fn sha256_hex_for_tests(data: &[u8]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f");
    std::fs::write(&p, data).unwrap();
    cull_ml::sha256_file(&p).unwrap()
}

#[cfg(test)]
mod tests {
    #[test]
    fn camera_names() {
        use super::camera_name;
        assert_eq!(camera_name(Some("NIKON CORPORATION"), Some("NIKON D750")).as_deref(), Some("NIKON D750"));
        assert_eq!(camera_name(Some("Canon"), Some("Canon EOS R6")).as_deref(), Some("Canon EOS R6"));
        assert_eq!(camera_name(Some("SONY"), Some("ILCE-7M3")).as_deref(), Some("SONY ILCE-7M3"));
        assert_eq!(
            camera_name(Some("OLYMPUS IMAGING CORP."), Some("E-M1MarkII")).as_deref(),
            Some("OLYMPUS E-M1MarkII")
        );
        assert_eq!(camera_name(None, None), None);
    }

    #[test]
    fn scene_labels_apply_custom_only() {
        use super::apply_scene_labels;
        use cull_types::Scene;
        use std::collections::BTreeMap;
        let scenes = vec![
            Scene { id: 1, start_ms: Some(1000), end_ms: Some(2000), photo_ids: vec!["a".into()], label: None },
            Scene { id: 2, start_ms: Some(9_000_000), end_ms: Some(9_500_000), photo_ids: vec!["b".into()], label: None },
            Scene { id: 3, start_ms: None, end_ms: None, photo_ids: vec!["c".into()], label: None },
        ];
        let custom = BTreeMap::from([(2, "본식 입장".into()), (3, "   ".into())]);
        let labeled = apply_scene_labels(&scenes, &custom);
        assert_eq!(labeled[0].label, None);
        assert_eq!(labeled[1].label.as_deref(), Some("본식 입장"));
        assert_eq!(labeled[2].label, None);
    }

    #[test]
    fn a_full_disk_is_named_as_such() {
        use super::EngineError;
        use std::io::{Error, ErrorKind};
        let path = std::path::Path::new("/tmp/x");
        assert_eq!(EngineError::io(path, Error::from(ErrorKind::StorageFull)).code(), "diskFull");
        assert_eq!(EngineError::io(path, Error::from(ErrorKind::QuotaExceeded)).code(), "diskFull");
        let full = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
        assert_eq!(EngineError::Db(full).code(), "diskFull");
        assert_eq!(EngineError::io(path, Error::from(ErrorKind::Other)).code(), "internal");
    }
}

#[derive(Default)]
pub(crate) struct ProjectState {
    pub(crate) assets: Vec<PhotoAsset>,
    pub(crate) analyses: HashMap<String, AnalysisRow>,
    pub(crate) marks: HashMap<String, UserMark>,
    pub(crate) assessments: HashMap<String, Assessment>,
    pub(crate) groups: Vec<SimilarGroup>,
    pub(crate) scenes: Vec<Scene>,
    pub(crate) scene_of: HashMap<String, u32>,
}

impl ProjectState {
    /// Re-run setup grouping, visual/time scenes and 4-tier quota-aware decisions
    /// directly borrowing cached measures (zero embedding clones).
    pub(crate) fn decide(&mut self, settings: &CullSettings, target_count: Option<u32>) {
        let default_exif = ExifInfo::default();
        let facts: Vec<cull_analysis::PhotoFacts<'_>> = self
            .assets
            .iter()
            .filter_map(|a| {
                let row = self.analyses.get(&a.id)?;
                let metrics = row.metrics.as_ref()?;
                Some(cull_analysis::PhotoFacts {
                    id: &row.photo_id,
                    exif: row.exif.as_ref().unwrap_or(&default_exif),
                    metrics,
                    faces: &row.faces,
                    embedding: row.embedding.as_deref(),
                    embedding_space: if cull_ml::is_maximum_models_id(&row.models) {
                        cull_analysis::EmbeddingSpace::DinoV2
                    } else {
                        cull_analysis::EmbeddingSpace::ClipB32
                    },
                    aesthetic: row.aesthetic,
                    subject: row.subject.as_ref(),
                })
            })
            .collect();
        let groups = cull_analysis::group_setups(&facts, settings);
        let scenes = cull_analysis::split_scenes_visual(&facts, settings);
        let assessments = cull_analysis::assess_with_target(&facts, &groups, &scenes, settings, target_count);
        let ids: Vec<String> = facts.iter().map(|f| f.id.to_string()).collect();
        drop(facts);
        self.groups = groups;
        self.scenes = scenes;
        self.assessments = ids.into_iter().zip(assessments).collect();
        self.scene_of = self.scenes.iter().flat_map(|s| s.photo_ids.iter().map(move |id| (id.clone(), s.id))).collect();
    }

    pub(crate) fn cached_summary(&self) -> CachedSummary {
        let cover_thumb_path = self
            .assets
            .iter()
            .filter(|a| self.assessments.get(&a.id).map(|x| x.verdict) == Some(cull_types::Verdict::Keep))
            .chain(self.assets.iter().filter(|a| {
                self.assessments.get(&a.id).map(|x| x.verdict) == Some(cull_types::Verdict::Alternate)
            }))
            .chain(self.assets.iter())
            .find_map(|a| self.analyses.get(&a.id).and_then(|r| r.thumb_path.clone()))
            .filter(|p| p.exists());
        CachedSummary {
            photo_count: self.assets.len() as u32,
            analyzed_count: self.analyzed_count(),
            raw_count: self.assets.iter().filter(|a| a.primary.kind == FileKind::Raw).count() as u32,
            cover_thumb_path,
            counts: self.counts(),
        }
    }

    pub(crate) fn analyzed_count(&self) -> u32 {
        self.assets
            .iter()
            .filter(|a| self.analyses.get(&a.id).is_some_and(|r| r.metrics.is_some()))
            .count() as u32
    }

    pub(crate) fn counts(&self) -> DecisionCounts {
        let mut c = DecisionCounts::default();
        for a in &self.assets {
            // Only count photos that have both measurements and an AI assessment
            // so pending / freshly-flushed pre-decide photos don't briefly spike `toReview`.
            let Some(assessment) = self.assessments.get(&a.id) else {
                continue;
            };
            if !self.analyses.get(&a.id).is_some_and(|r| r.metrics.is_some()) {
                continue;
            }
            let default_mark = UserMark::default();
            c.add(final_decision(Some(assessment.verdict), self.marks.get(&a.id).unwrap_or(&default_mark)));
        }
        c
    }
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

/// Removes a project's job (analysis, upload) from its table when the job
/// thread ends, panic included.
pub(crate) struct Running<'a>(pub(crate) &'a Mutex<HashMap<String, Arc<AtomicBool>>>, pub(crate) &'a str);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.lock().remove(self.1);
    }
}

struct OwnedRunning(Arc<Engine>, String);

impl Drop for OwnedRunning {
    fn drop(&mut self) {
        self.0.running.lock().remove(&self.1);
    }
}

/// Counts a job that runs on its caller's thread (an export) until dropped.
pub(crate) struct Counted<'a>(&'a AtomicUsize);

impl<'a> Counted<'a> {
    pub(crate) fn new(count: &'a AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Counted(count)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

const MAX_CACHED_STATES: usize = 2;

pub struct Engine {
    pub(crate) config: EngineConfig,
    pub(crate) store: Mutex<Store>,
    pub(crate) models: RwLock<Option<Arc<cull_ml::ModelSet>>>,
    models_error: RwLock<Option<String>>,
    models_ready: (Mutex<bool>, Condvar),
    pub(crate) states: Mutex<HashMap<String, Arc<Mutex<ProjectState>>>>,
    state_lru: Mutex<VecDeque<String>>,
    cache_bytes: Mutex<Option<u64>>,
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub(crate) settings: RwLock<settings::AppSettings>,
    pub(crate) secrets: Option<Arc<dyn account::SecretStore>>,
    pub(crate) uploads: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Exports under way ([`Counted`]).
    pub(crate) exports: AtomicUsize,
    pub(crate) pack: modelpack::PackManager,
    /// Origin of the Pelli API ([`pelli::api_url`]).
    pub(crate) api_url: RwLock<String>,
    pub(crate) plus: plus::PlusState,
    pub(crate) telemetry: telemetry::Telemetry,
    /// Analysis worker threads forced by the host (CLI benchmarks), instead
    /// of the count derived from the settings.
    worker_override: RwLock<Option<usize>>,
}

impl Engine {
    fn open_base(config: EngineConfig, ready: bool) -> Result<Arc<Engine>> {
        std::fs::create_dir_all(&config.cache_dir).map_err(|e| EngineError::io(&config.cache_dir, e))?;
        let store = Store::open(&config.data_dir.join("library.sqlite"))?;
        let settings = settings::AppSettings::load(&store, &config.cache_dir);
        let secrets = config.secrets.clone();
        let pack = modelpack::PackManager::new(
            config.pack_dir.clone().unwrap_or_else(|| config.data_dir.join("models").join("maximum")),
        );
        Ok(Arc::new(Engine {
            secrets,
            pack,
            api_url: RwLock::new(pelli::api_url()),
            plus: plus::PlusState::new(),
            telemetry: telemetry::Telemetry::default(),
            worker_override: RwLock::new(None),
            config,
            store: Mutex::new(store),
            models: RwLock::new(None),
            models_error: RwLock::new(None),
            models_ready: (Mutex::new(ready), Condvar::new()),
            states: Mutex::new(HashMap::new()),
            state_lru: Mutex::new(VecDeque::new()),
            cache_bytes: Mutex::new(None),
            running: Mutex::new(HashMap::new()),
            uploads: Mutex::new(HashMap::new()),
            exports: AtomicUsize::new(0),
            settings: RwLock::new(settings),
        }))
    }

    pub fn open(config: EngineConfig) -> Result<Arc<Engine>> {
        let engine = Self::open_base(config, true)?;
        engine.reload_models();
        engine.init_model_pack();
        Ok(engine)
    }

    /// Opens the engine immediately and loads ONNX models on a background thread
    /// so the desktop window appears without waiting for DirectML / SHA-256 init.
    pub fn open_deferred(config: EngineConfig) -> Result<Arc<Engine>> {
        let engine = Self::open_base(config, false)?;
        let bg = engine.clone();
        let spawned = std::thread::Builder::new().name("models-load".into()).spawn(move || {
            bg.reload_models();
            bg.init_model_pack();
            let (lock, cvar) = &bg.models_ready;
            *lock.lock() = true;
            cvar.notify_all();
        });
        if let Err(e) = spawned {
            log::warn!("cannot spawn background model loader ({e}); loading synchronously");
            engine.reload_models();
            engine.init_model_pack();
            let (lock, cvar) = &engine.models_ready;
            *lock.lock() = true;
            cvar.notify_all();
        }
        Ok(engine)
    }

    pub(crate) fn ensure_models_loaded(&self) {
        let (lock, cvar) = &self.models_ready;
        let mut ready = lock.lock();
        while !*ready {
            cvar.wait(&mut ready);
        }
    }

    pub(crate) fn invalidate_cache_size(&self) {
        *self.cache_bytes.lock() = None;
    }

    /// selo runs 100% locally with no background telemetry or remote licence check.
    pub fn start_services(self: &Arc<Self>) {}

    /// ONNX Runtime options from the settings.
    pub(crate) fn ml_options(&self) -> cull_ml::RuntimeOptions {
        let acceleration = if self.settings.read().acceleration == settings::AccelerationSetting::Cpu {
            cull_ml::Acceleration::CpuOnly
        } else {
            cull_ml::Acceleration::Auto
        };
        cull_ml::RuntimeOptions {
            acceleration,
            // Never write next to the models (they may be in a signed bundle).
            checksum_cache_dir: Some(self.config.data_dir.clone()),
            accelerator_cache_dir: Some(self.config.cache_dir.join("ml-compiled")),
            memory_bytes: system::total_memory_bytes(),
            ..Default::default()
        }
    }

    /// Analysis worker threads: the host's override, else from the settings.
    pub fn worker_threads(&self) -> usize {
        self.worker_override.read().unwrap_or_else(|| self.settings.read().worker_threads()).clamp(1, 64)
    }

    /// Force the number of analysis worker threads (`None`: from the
    /// settings). Not stored: for benchmarks.
    pub fn set_worker_threads(&self, n: Option<usize>) {
        *self.worker_override.write() = n.filter(|&n| n > 0);
    }

    /// (Re)load the ONNX models with the current acceleration settings.
    /// Failures are kept and reported by [`Engine::models_status`]; the
    /// engine keeps working without ML (technical measures only).
    pub fn reload_models(&self) {
        let opts = self.ml_options();
        self.release_maximum_models();
        match cull_ml::ModelSet::load(&self.config.models_dir, &opts) {
            Ok(m) => {
                let m = Arc::new(m);
                *self.models.write() = Some(m.clone());
                *self.models_error.write() = None;
                // Create the sessions of the analysis workers now, in the
                // background, so the first analysis does not wait for them.
                let workers = self.worker_threads();
                let precision = self.settings.read().precision;
                let spawned = std::thread::Builder::new()
                    .name("models-prepare".into())
                    .spawn(move || m.prepare_for(workers, precision));
                if let Err(e) = spawned {
                    log::warn!("cannot prepare the models in the background: {e}");
                }
            }
            Err(e) => {
                log::warn!("models unavailable: {e}");
                *self.models.write() = None;
                *self.models_error.write() = Some(e.to_string());
            }
        }
    }

    pub fn models(&self) -> Option<Arc<cull_ml::ModelSet>> {
        self.ensure_models_loaded();
        self.models.read().clone()
    }

    /// `(capabilities, load error)` (non-blocking while background startup loads).
    pub fn models_status(&self) -> (cull_ml::Capabilities, Option<String>) {
        let caps = self.models.read().as_ref().map(|m| m.capabilities()).unwrap_or_default();
        (caps, self.models_error.read().clone())
    }

    pub fn events(&self) -> &Arc<dyn EventSink> {
        &self.config.events
    }

    pub fn url_for(&self, path: &Path) -> String {
        (self.config.url_mapper)(path)
    }

    pub fn cache_dir(&self) -> &Path {
        &self.config.cache_dir
    }

    pub(crate) fn project_cache_dir(&self, project_id: &str) -> PathBuf {
        self.config.cache_dir.join(project_id)
    }

    // -- projects ----------------------------------------------------------

    pub fn list_projects(&self) -> Result<Vec<ProjectSummary>> {
        let rows = self.store.lock().projects()?;
        rows.iter().map(|p| self.summary(p)).collect()
    }

    /// Scan a folder and create (or reopen) its project. A folder without
    /// photo is `NoPhotos` and changes nothing: a project opened before
    /// (its folder now empty, unmounted or scanned without its subfolders)
    /// keeps its photos, marks and analyses.
    pub fn open_folder(&self, path: &Path, recursive: bool) -> Result<ProjectSummary> {
        let root = std::fs::canonicalize(path).map_err(|_| EngineError::FolderNotFound(path.display().to_string()))?;
        if !root.is_dir() {
            return Err(EngineError::FolderNotFound(root.display().to_string()));
        }
        let key = root.to_string_lossy().to_string();
        let id = sha1_hex(&if cfg!(any(target_os = "windows", target_os = "macos")) {
            key.to_lowercase()
        } else {
            key.clone()
        })[..16]
            .to_string();
        if self.is_running(&id) {
            return Err(EngineError::AlreadyRunning);
        }
        let opts = cull_decode::ScanOptions { recursive, ..Default::default() };
        let assets = cull_decode::scan_folder(&root, &opts)?;
        if assets.is_empty() {
            return Err(EngineError::NoPhotos);
        }
        let now = now_ms();
        let defaults = self.settings.read().cull.clone();
        let mut row = {
            let mut store = self.store.lock();
            let existing = store.project(&id)?;
            let row = ProjectRow {
                id: id.clone(),
                name: root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| key.clone()),
                root_path: root.clone(),
                recursive,
                created_at: existing.as_ref().map(|e| e.created_at).unwrap_or(now),
                last_opened_at: now,
                analyzed_at: existing.as_ref().and_then(|e| e.analyzed_at),
                precision: existing.as_ref().and_then(|e| e.precision),
                target_count: existing.as_ref().and_then(|e| e.target_count),
                reserve_count: existing.as_ref().map(|e| e.reserve_count).unwrap_or(0),
                event_type: existing.as_ref().map(|e| e.event_type).unwrap_or_default(),
                reviewer_a: existing.as_ref().map(|e| e.reviewer_a.clone()).unwrap_or_default(),
                reviewer_b: existing.as_ref().map(|e| e.reviewer_b.clone()).unwrap_or_default(),
                scene_labels: existing.as_ref().map(|e| e.scene_labels.clone()).unwrap_or_default(),
                summary: None,
                settings: existing.map(|e| e.settings).unwrap_or_else(|| defaults.clone()),
            };
            store.upsert_project(&row)?;
            store.sync_photos(&id, &assets)?;
            row
        };
        self.states.lock().remove(&id);
        self.state_lru.lock().retain(|k| k != &id);
        let state = self.state(&id)?;
        // A project that never got a photo analysed is still a new one: it
        // follows the current defaults (they may have changed since).
        let untouched = row.analyzed_at.is_none() && state.lock().analyses.is_empty() && !self.is_running(&id);
        drop(state);
        if untouched && row.settings != defaults {
            row.settings = defaults;
            self.store.lock().upsert_project(&row)?;
        }
        self.summary(&row)
    }

    pub fn remove_project(&self, project_id: &str) -> Result<()> {
        self.cancel_analysis(project_id);
        self.store.lock().delete_project(project_id)?;
        self.states.lock().remove(project_id);
        self.state_lru.lock().retain(|k| k != project_id);
        let dir = self.project_cache_dir(project_id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| EngineError::io(&dir, e))?;
        }
        self.invalidate_cache_size();
        Ok(())
    }

    pub(crate) fn project_row(&self, project_id: &str) -> Result<ProjectRow> {
        self.store.lock().project(project_id)?.ok_or_else(|| EngineError::ProjectNotFound(project_id.to_string()))
    }

    fn touch_state_lru(&self, project_id: &str) {
        let mut lru = self.state_lru.lock();
        lru.retain(|k| k != project_id);
        lru.push_back(project_id.to_string());
        let running = self.running.lock();
        let mut states = self.states.lock();
        while lru.len() > MAX_CACHED_STATES {
            let Some(pos) = lru.iter().position(|id| id != project_id && !running.contains_key(id)) else {
                break;
            };
            if let Some(evicted) = lru.remove(pos) {
                states.remove(&evicted);
            }
        }
    }

    /// Loaded state of a project (built from the database on first access, bounded by LRU).
    pub(crate) fn state(&self, project_id: &str) -> Result<Arc<Mutex<ProjectState>>> {
        let existing = self.states.lock().get(project_id).cloned();
        if let Some(s) = existing {
            self.touch_state_lru(project_id);
            return Ok(s);
        }
        let row = self.project_row(project_id)?;
        let (assets, analyses, marks) = {
            let store = self.store.lock();
            (store.photos(project_id)?, store.analyses(project_id)?, store.marks(project_id)?)
        };
        let mut state = ProjectState {
            assets,
            analyses: analyses.into_iter().map(|a| (a.photo_id.clone(), a)).collect(),
            marks: marks.into_iter().collect(),
            ..Default::default()
        };
        state.decide(&row.settings, row.target_count);
        let cached = state.cached_summary();
        let _ = self.store.lock().save_project_summary(project_id, Some(&cached));
        let state = Arc::new(Mutex::new(state));
        self.states.lock().insert(project_id.to_string(), state.clone());
        self.touch_state_lru(project_id);
        Ok(state)
    }

    fn summary_from_cached(&self, p: &ProjectRow, c: &CachedSummary) -> ProjectSummary {
        let cover = c.cover_thumb_path.as_ref().filter(|path| path.exists());
        ProjectSummary {
            id: p.id.clone(),
            name: p.name.clone(),
            root_path: p.root_path.to_string_lossy().into_owned(),
            photo_count: c.photo_count,
            analyzed_count: c.analyzed_count,
            raw_count: c.raw_count,
            created_at: p.created_at,
            last_opened_at: p.last_opened_at,
            analyzed_at: p.analyzed_at,
            cover_thumb_url: cover.map(|path| self.url_for(path)),
            counts: c.counts,
            settings: p.settings.clone(),
            precision: p.precision,
            target_count: p.target_count,
            reserve_count: p.reserve_count,
            event_type: p.event_type,
            reviewer_a: p.reviewer_a.clone(),
            reviewer_b: p.reviewer_b.clone(),
            scene_labels: p.scene_labels.clone(),
        }
    }

    fn summary(&self, p: &ProjectRow) -> Result<ProjectSummary> {
        let existing = self.states.lock().get(&p.id).cloned();
        if let Some(state) = existing {
            let cached = state.lock().cached_summary();
            let _ = self.store.lock().save_project_summary(&p.id, Some(&cached));
            return Ok(self.summary_from_cached(p, &cached));
        }
        if let Some(cached) = &p.summary {
            return Ok(self.summary_from_cached(p, cached));
        }
        // One-time backfill for legacy projects without `summary_json`.
        let state = self.state(&p.id)?;
        let cached = state.lock().cached_summary();
        let _ = self.store.lock().save_project_summary(&p.id, Some(&cached));
        Ok(self.summary_from_cached(p, &cached))
    }

    /// Update project-level goal metadata (target quota, reserve count, event preset,
    /// reviewer names, and custom chapter/scene labels).
    pub fn update_project_meta(&self, project_id: &str, patch: ProjectMetaPatch) -> Result<ProjectSummary> {
        let mut row = self.project_row(project_id)?;
        let target_changed = patch.target_count.is_some();
        if let Some(target) = patch.target_count {
            row.target_count = target.filter(|&n| n > 0);
        }
        if let Some(reserve) = patch.reserve_count {
            row.reserve_count = reserve;
        }
        if let Some(event_type) = patch.event_type {
            row.event_type = event_type;
        }
        if let Some(reviewer_a) = patch.reviewer_a {
            row.reviewer_a = reviewer_a.trim().to_string();
        }
        if let Some(reviewer_b) = patch.reviewer_b {
            row.reviewer_b = reviewer_b.trim().to_string();
        }
        if let Some(scene_labels) = patch.scene_labels {
            for (scene_id, label) in scene_labels {
                let trimmed = label.trim();
                if trimmed.is_empty() {
                    row.scene_labels.remove(&scene_id);
                } else {
                    row.scene_labels.insert(scene_id, trimmed.to_string());
                }
            }
        }
        self.store.lock().upsert_project(&row)?;
        if target_changed {
            if let Some(state) = self.states.lock().get(project_id).cloned() {
                state.lock().decide(&row.settings, row.target_count);
            }
        }
        self.summary(&row)
    }

    pub fn get_project(&self, project_id: &str) -> Result<ProjectData> {
        let row = self.project_row(project_id)?;
        let summary = self.summary(&row)?;
        let state = self.state(project_id)?;
        let st = state.lock();
        let photos = st.assets.iter().map(|a| self.photo_view(&st, a)).collect();
        let scenes = st
            .scenes
            .iter()
            .map(|s| {
                let mut out = s.clone();
                out.label = row.scene_labels.get(&s.id).filter(|v| !v.trim().is_empty()).cloned();
                out
            })
            .collect();
        Ok(ProjectData { project: summary, photos, groups: st.groups.clone(), scenes })
    }

    pub(crate) fn photo_view(&self, st: &ProjectState, a: &PhotoAsset) -> PhotoView {
        let row = st.analyses.get(&a.id);
        let mark = st.marks.get(&a.id).cloned().unwrap_or_default();
        let assessment = st.assessments.get(&a.id).cloned();
        let exif = row.and_then(|r| r.exif.clone()).unwrap_or_default();
        let all_files = std::iter::once(&a.primary).chain(a.companions.iter());
        let has_raw = all_files.clone().any(|f| f.kind == FileKind::Raw);
        let has_jpeg = all_files.clone().any(|f| f.kind == FileKind::Jpeg);
        let camera = camera_name(exif.camera_make.as_deref(), exif.camera_model.as_deref());
        let status = match row {
            None => PhotoStatus::Pending,
            Some(r) if r.error.is_some() && r.metrics.is_none() => PhotoStatus::Error,
            Some(_) => PhotoStatus::Analyzed,
        };
        PhotoView {
            id: a.id.clone(),
            rel_path: a.rel_path.clone(),
            file_name: a
                .primary
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| a.rel_path.clone()),
            kind: a.primary.kind,
            has_raw,
            has_jpeg,
            size_bytes: all_files.map(|f| f.size).sum(),
            captured_at: exif.captured_at_ms,
            width: exif.width,
            height: exif.height,
            exif: ExifSummary {
                camera,
                lens: exif.lens.clone(),
                iso: exif.iso,
                shutter: exif.exposure_time_s.and_then(format_shutter),
                aperture: exif.f_number,
                focal_length: exif.focal_length_mm,
            },
            thumb_url: row.and_then(|r| r.thumb_path.as_ref()).map(|p| self.url_for(p)),
            status,
            error: row.and_then(|r| r.error.clone()),
            decision: final_decision(assessment.as_ref().map(|x| x.verdict), &mark),
            assessment,
            faces: row
                .map(|r| {
                    r.faces
                        .iter()
                        .map(|f| FaceView {
                            bbox: f.bbox,
                            confidence: f.confidence,
                            right_eye_open: f.right_eye_open,
                            left_eye_open: f.left_eye_open,
                            eyes_closed: f.eyes_closed(pipeline::EYE_OPEN_THRESHOLD),
                            sharpness: f.sharpness,
                            smile: f.expression.and_then(|e| e.smile),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            mark,
            scene_id: st.scene_of.get(&a.id).copied(),
        }
    }

    // -- decisions ---------------------------------------------------------

    /// Re-run decisions with new settings (instant: cached measures).
    pub fn recompute(&self, project_id: &str, settings: CullSettings) -> Result<ProjectData> {
        let mut row = self.project_row(project_id)?;
        row.settings = settings.clone();
        self.store.lock().upsert_project(&row)?;
        let state = self.state(project_id)?;
        state.lock().decide(&settings, row.target_count);
        self.get_project(project_id)
    }

    pub fn set_marks(&self, project_id: &str, photo_ids: &[String], patch: MarkPatch) -> Result<Vec<PhotoView>> {
        let state = self.state(project_id)?;
        let mut st = state.lock();
        let (changed, positions) = {
            let index: HashMap<&str, usize> =
                st.assets.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
            let mut staged: HashMap<&str, UserMark> = HashMap::with_capacity(photo_ids.len());
            let mut changed = Vec::with_capacity(photo_ids.len());
            let mut positions = Vec::with_capacity(photo_ids.len());
            for id in photo_ids {
                let Some(&pos) = index.get(id.as_str()) else {
                    return Err(EngineError::PhotoNotFound(id.clone()));
                };
                let mark = staged
                    .entry(id.as_str())
                    .or_insert_with(|| st.marks.get(id).cloned().unwrap_or_default());
                patch.apply(mark);
                changed.push((id.clone(), mark.clone()));
                positions.push(pos);
            }
            (changed, positions)
        };
        self.store.lock().save_marks(project_id, &changed, now_ms())?;
        for (id, mark) in &changed {
            st.marks.insert(id.clone(), mark.clone());
        }
        let cached = st.cached_summary();
        let views = positions.into_iter().map(|i| self.photo_view(&st, &st.assets[i])).collect();
        drop(st);
        let _ = self.store.lock().save_project_summary(project_id, Some(&cached));
        Ok(views)
    }

    // -- analysis ----------------------------------------------------------

    pub fn is_running(&self, project_id: &str) -> bool {
        self.running.lock().contains_key(project_id)
    }

    /// A job the photographer started is under way: an analysis, an export,
    /// an upload to Pelli or the Maximum pack (download, preparation). The
    /// desktop shell installs an app update only once none is.
    pub fn busy(&self) -> bool {
        !self.running.lock().is_empty()
            || !self.uploads.lock().is_empty()
            || self.exports.load(Ordering::SeqCst) > 0
            || self.pack.is_busy()
    }

    /// Start (or resume) the analysis of a project in the background.
    /// Photos already analysed with the same file and models are skipped.
    pub fn start_analysis(self: &Arc<Self>, project_id: &str, settings: CullSettings) -> Result<()> {
        self.start_analysis_with_options(project_id, settings, false)
    }

    /// Start the analysis of a project in the background. When `fresh` is true,
    /// cached AI analyses are cleared first so every photo is re-analysed from 0%
    /// (user marks, ratings, notes and votes are preserved).
    pub fn start_analysis_with_options(
        self: &Arc<Self>,
        project_id: &str,
        settings: CullSettings,
        fresh: bool,
    ) -> Result<()> {
        let mut row = self.project_row(project_id)?;
        let cancel = {
            let mut running = self.running.lock();
            if running.contains_key(project_id) {
                return Err(EngineError::AlreadyRunning);
            }
            let flag = Arc::new(AtomicBool::new(false));
            running.insert(project_id.to_string(), flag.clone());
            flag
        };
        let running_guard = OwnedRunning(self.clone(), project_id.to_string());
        if fresh {
            self.store.lock().clear_analyses(project_id)?;
            row.analyzed_at = None;
            if let Some(state) = self.states.lock().get(project_id).cloned() {
                let mut st = state.lock();
                st.analyses.clear();
                st.assessments.clear();
                st.groups.clear();
                st.scenes.clear();
                st.scene_of.clear();
            }
        }
        row.settings = settings;
        self.store.lock().upsert_project(&row)?;
        let engine = self.clone();
        let project_id = project_id.to_string();
        std::thread::Builder::new()
            .name(format!("analysis-{project_id}"))
            .spawn(move || {
                let _running = running_guard;
                let job = AnalysisJob { engine: &engine, project: row, cancel, app: true };
                let result =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.run())).unwrap_or_else(|_| {
                        Err(EngineError::Remote { code: "internal".into(), message: "internal error".into() })
                    });
                if let Err(e) = result {
                    log::error!("analysis failed: {e}");
                    let mut payload = commands::error_json(&e);
                    payload["projectId"] = project_id.clone().into();
                    engine.events().emit("analysis-error", payload);
                }
            })
            .map_err(|e| EngineError::io(Path::new("thread"), e))?;
        Ok(())
    }

    pub fn cancel_analysis(&self, project_id: &str) {
        if let Some(flag) = self.running.lock().get(project_id) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    /// Blocking variant for the CLI and tests (developer tools): Maximum
    /// precision whenever the pack is ready, no telemetry.
    pub fn analyze_blocking(self: &Arc<Self>, project_id: &str, settings: CullSettings) -> Result<AnalysisSummary> {
        let mut row = self.project_row(project_id)?;
        row.settings = settings;
        self.store.lock().upsert_project(&row)?;
        let job = AnalysisJob { engine: self, project: row, cancel: Arc::new(AtomicBool::new(false)), app: false };
        job.run()
    }

    // -- previews & search -------------------------------------------------

    /// Path of a full-quality JPEG of the photo for the loupe: the original
    /// JPEG when there is one, else the RAW's embedded JPEG (extracted once
    /// into the cache).
    pub fn large_preview_path(&self, project_id: &str, photo_id: &str) -> Result<PathBuf> {
        let state = self.state(project_id)?;
        let asset = state
            .lock()
            .assets
            .iter()
            .find(|a| a.id == photo_id)
            .cloned()
            .ok_or_else(|| EngineError::PhotoNotFound(photo_id.to_string()))?;
        if asset.primary.kind == FileKind::Jpeg {
            return Ok(asset.primary.path.clone());
        }
        let cached = self.project_cache_dir(project_id).join(format!("{photo_id}.f.jpg"));
        if cached.exists() {
            return Ok(cached);
        }
        let bytes = match cull_decode::best_jpeg_bytes(&asset.primary) {
            Ok(b) => b,
            Err(e) => {
                // RAW without usable preview: fall back to its JPEG twin.
                match asset.companions.iter().find(|c| c.kind == FileKind::Jpeg) {
                    Some(twin) => return Ok(twin.path.clone()),
                    None => return Err(e.into()),
                }
            }
        };
        pipeline::write_atomic(&cached, &bytes)?;
        self.invalidate_cache_size();
        Ok(cached)
    }

    pub fn large_preview(&self, project_id: &str, photo_id: &str) -> Result<String> {
        Ok(self.url_for(&self.large_preview_path(project_id, photo_id)?))
    }

    /// Natural-language search over CLIP embeddings, best first (Plus
    /// only). The query is embedded by the text tower of the CLIP model that
    /// analysed the project (ViT-B/32 in Standard precision, ViT-L/14 in
    /// Maximum: their embeddings are not comparable), and only photos
    /// analysed by that model are ranked.
    pub fn search(&self, project_id: &str, query: &str) -> Result<Vec<SearchHit>> {
        let prompt = query::to_clip_prompt(query);
        let maximum = self.project_row(project_id)?.precision == Some(cull_types::Precision::Maximum);
        let q = if maximum {
            self.maximum_text().ok_or(EngineError::SearchUnavailable)?.embed_text(&prompt)?
        } else {
            let models = self.models().ok_or(EngineError::SearchUnavailable)?;
            if !models.capabilities().text_search {
                return Err(EngineError::SearchUnavailable);
            }
            models.embed_text(&prompt)?
        };
        let state = self.state(project_id)?;
        let st = state.lock();
        let mut hits: Vec<SearchHit> = st
            .assets
            .iter()
            .filter_map(|a| {
                let row = st.analyses.get(&a.id)?;
                if cull_ml::is_maximum_models_id(&row.models) != maximum {
                    return None;
                }
                let e = if maximum { row.search_embedding.as_ref()? } else { row.embedding.as_ref()? };
                if e.len() != q.len() {
                    return None;
                }
                let score = e.iter().zip(&q).map(|(x, y)| x * y).sum::<f32>();
                Some(SearchHit { photo_id: a.id.clone(), score })
            })
            .collect();
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        // CLIP similarities of matching photos sit ~0.05 above the rest:
        // keep a band below the best hit instead of an absolute threshold.
        if let Some(best) = hits.first().map(|h| h.score) {
            hits.retain(|h| h.score >= best - 0.06);
        }
        hits.truncate(500);
        Ok(hits)
    }

    // -- cache -------------------------------------------------------------

    pub fn cache_size(&self) -> u64 {
        if let Some(cached) = *self.cache_bytes.lock() {
            return cached;
        }
        fn walk(p: &Path) -> u64 {
            let Ok(rd) = std::fs::read_dir(p) else { return 0 };
            rd.flatten()
                .map(|e| match e.file_type() {
                    Ok(t) if t.is_dir() => walk(&e.path()),
                    Ok(_) => e.metadata().map(|m| m.len()).unwrap_or(0),
                    Err(_) => 0,
                })
                .sum()
        }
        let total = walk(&self.config.cache_dir);
        *self.cache_bytes.lock() = Some(total);
        total
    }

    /// Delete every cached preview. Analyses are kept; thumbnails are
    /// regenerated by the next analysis run (cheap: decode only).
    pub fn clear_cache(&self) -> Result<()> {
        if !self.running.lock().is_empty() {
            return Err(EngineError::AlreadyRunning);
        }
        let dir = &self.config.cache_dir;
        if dir.exists() {
            for e in std::fs::read_dir(dir).map_err(|e| EngineError::io(dir, e))?.flatten() {
                if e.file_name() == "ml-compiled" {
                    continue;
                }
                let p = e.path();
                let r = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
                r.map_err(|e| EngineError::io(&p, e))?;
            }
        }
        self.store.lock().clear_thumb_paths()?;
        for state in self.states.lock().values() {
            for row in state.lock().analyses.values_mut() {
                row.thumb_path = None;
            }
        }
        self.invalidate_cache_size();
        Ok(())
    }
}
