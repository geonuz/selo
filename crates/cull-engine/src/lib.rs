pub mod backup;
pub mod commands;
pub mod export;
pub mod modelpack;
pub mod pipeline;
pub mod query;
pub mod redact;
pub mod settings;
pub mod stats;
pub mod store;
pub mod system;
#[cfg(test)]
mod testing;
pub mod view;

use crate::pipeline::AnalysisJob;
use crate::store::{AnalysisRow, CachedSummary, ProjectRow, Store};
use crate::view::*;
use cull_types::{
    final_decision, Assessment, CullSettings, ExifInfo, FileKind, PhotoAsset, Scene, SimilarGroup, UserMark,
};
use parking_lot::{Condvar, Mutex, RwLock};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use cull_analysis;
pub use cull_decode;
pub use cull_ml;
pub use cull_types;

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
    #[error("natural-language search needs the SigLIP 2 models")]
    SearchUnavailable,
    #[error("not enough disk space: {needed} bytes needed, {free} free")]
    DiskFull { needed: u64, free: u64 },
    #[error("{code}: {message}")]
    Remote { code: String, message: String },
}

impl EngineError {
    pub fn io(path: &Path, source: std::io::Error) -> Self {
        EngineError::Io { path: path.display().to_string(), source }
    }

    pub fn code(&self) -> &str {
        use std::io::ErrorKind;
        fn io_code(e: &std::io::Error) -> &'static str {
            match e.kind() {
                ErrorKind::PermissionDenied => "permissionDenied",
                ErrorKind::NotFound => "notFound",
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
            EngineError::DiskFull { .. } => "diskFull",
            EngineError::Remote { code, .. } => code.as_str(),
        }
    }
}

pub type Result<T> = std::result::Result<T, EngineError>;

pub trait EventSink: Send + Sync {
    fn emit(&self, event: &str, payload: serde_json::Value);
}

pub struct NullSink;
impl EventSink for NullSink {
    fn emit(&self, _: &str, _: serde_json::Value) {}
}

pub type UrlMapper = Arc<dyn Fn(&Path) -> String + Send + Sync>;

pub struct EngineConfig {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    /// Where the AI models are downloaded; the app must be able to write there.
    pub models_dir: PathBuf,
    pub url_mapper: UrlMapper,
    pub events: Arc<dyn EventSink>,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn sha1_hex(s: &str) -> String {
    sha1_smol::Sha1::from(s).digest().to_string()
}

fn moved_photos(root: &Path, recursive: bool, scanned: &[PhotoAsset], known: Vec<PhotoAsset>) -> Vec<PhotoAsset> {
    let seen: HashSet<&str> = scanned.iter().map(|a| a.id.as_str()).collect();
    // One listing per folder: much faster on a NAS than one query per photo.
    let mut listings: HashMap<PathBuf, HashSet<std::ffi::OsString>> = HashMap::new();
    known
        .into_iter()
        .filter(|a| {
            let path = &a.primary.path;
            let original = root.join(a.rel_path.split('/').collect::<PathBuf>());
            if seen.contains(a.id.as_str()) || *path == original || (!recursive && a.rel_path.contains('/')) {
                return false;
            }
            let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else { return false };
            let names = listings.entry(dir.to_path_buf()).or_insert_with(|| {
                std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name()).collect()
            });
            names.contains(name)
        })
        .collect()
}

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

pub const THUMB_EDGE: u32 = 480;
pub const ANALYSIS_EDGE: u32 = 1440;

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
    fn the_first_question_about_the_models_waits_for_their_load() {
        use std::time::Duration;
        struct Silent;
        impl super::EventSink for Silent {
            fn emit(&self, _event: &str, _payload: serde_json::Value) {}
        }
        let tmp = tempfile::tempdir().unwrap();
        // Still at launch: opened, with the load not started.
        let engine = super::Engine::open_base(super::EngineConfig {
            data_dir: tmp.path().join("data"),
            cache_dir: tmp.path().join("cache"),
            models_dir: tmp.path().join("no-models"),
            url_mapper: std::sync::Arc::new(|p: &std::path::Path| p.display().to_string()),
            events: std::sync::Arc::new(Silent),
        })
        .unwrap();
        let (answer, answered) = std::sync::mpsc::channel();
        let asking = engine.clone();
        std::thread::spawn(move || answer.send(asking.models_status().1));
        assert!(answered.recv_timeout(Duration::from_millis(200)).is_err(), "answered before the load");
        engine.load_models_at_launch();
        let error = answered.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(error.is_some(), "the answer comes from the finished load");
    }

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
    fn the_oldest_previews_make_room() {
        let tmp = tempfile::tempdir().unwrap();
        let start = std::time::SystemTime::now();
        let paths = ["new", "old", "older"].map(|n| tmp.path().join(n));
        for (age, path) in paths.iter().enumerate() {
            std::fs::write(path, [0; 10]).unwrap();
            let file = std::fs::File::options().write(true).open(path).unwrap();
            file.set_modified(start - std::time::Duration::from_secs(60 * age as u64)).unwrap();
        }
        super::drop_oldest(tmp.path(), &paths[0], 20);
        assert_eq!(paths.each_ref().map(|p| p.exists()), [true, true, false]);
        super::drop_oldest(tmp.path(), &paths[2], 5);
        assert_eq!(paths.each_ref().map(|p| p.exists()), [false, false, false]);
    }

    fn shoot(dir: &std::path::Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let folder = dir.join("shoot");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(name), bytes).unwrap();
        folder
    }

    #[test]
    fn an_edited_photo_gets_a_new_large_preview() {
        let tmp = tempfile::tempdir().unwrap();
        let png = |colour: u8| {
            let mut out = std::io::Cursor::new(Vec::new());
            let img = image::RgbImage::from_pixel(32, 24, image::Rgb([colour; 3]));
            img.write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        let folder = shoot(tmp.path(), "IMG_1.png", &png(20));
        let engine = crate::testing::test_engine(tmp.path(), std::sync::Arc::new(crate::NullSink));
        let project = engine.open_folder(&folder, false).unwrap().id;
        let photo = engine.get_project(&project).unwrap().photos[0].id.clone();
        let first = engine.large_preview_path(&project, &photo, false).unwrap();
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(&first).unwrap().set_modified(long_ago).unwrap();
        assert_eq!(engine.large_preview_path(&project, &photo, false).unwrap(), first);
        let used = std::fs::metadata(&first).unwrap().modified().unwrap();
        assert!(used > long_ago + std::time::Duration::from_secs(1800), "a copy in use is not the oldest");
        let file = folder.join("IMG_1.png");
        std::fs::write(&file, png(200)).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
        let second = engine.large_preview_path(&project, &photo, false).unwrap();
        assert_ne!(second, first);
        assert_ne!(std::fs::read(&second).unwrap(), std::fs::read(&first).unwrap());
        assert_ne!(engine.large_preview_path(&project, &photo, true).unwrap(), second);
        engine.remove_project(&project).unwrap();
        assert!(!first.exists() && !second.exists(), "forgotten with their project");
    }

    #[test]
    fn a_heavy_jpeg_is_shown_from_a_smaller_copy() {
        let tmp = tempfile::tempdir().unwrap();
        // Noise: over 2 MB, as a camera JPEG.
        let mut seed = 1u32;
        let noise = image::RgbImage::from_fn(2000, 3000, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            image::Rgb([(seed >> 24) as u8, (seed >> 16) as u8, 90])
        });
        let folder = shoot(tmp.path(), "IMG_1.jpg", &crate::cull_decode::encode_jpeg(&noise, 90));
        let engine = crate::testing::test_engine(tmp.path(), std::sync::Arc::new(crate::NullSink));
        let project = engine.open_folder(&folder, false).unwrap().id;
        let photo = engine.get_project(&project).unwrap().photos[0].id.clone();
        let screen = engine.large_preview_path(&project, &photo, false).unwrap();
        assert_eq!(image::image_dimensions(&screen).unwrap(), (1707, 2560));
        assert!(engine.large_preview_path(&project, &photo, true).unwrap().ends_with("shoot/IMG_1.jpg"));
    }

    #[test]
    fn a_new_analysis_waits_for_the_cancelled_one() {
        use std::sync::atomic::AtomicBool;
        use std::sync::Arc;
        let tmp = tempfile::tempdir().unwrap();
        let jpeg = crate::cull_decode::encode_jpeg(&image::RgbImage::new(32, 24), 80);
        let folder = shoot(tmp.path(), "IMG_1.jpg", &jpeg);
        let engine = crate::testing::test_engine(tmp.path(), Arc::new(crate::NullSink));
        let project = engine.open_folder(&folder, false).unwrap().id;
        let settings = crate::cull_types::CullSettings::default();

        engine.running.lock().insert(project.clone(), Arc::new(AtomicBool::new(false)));
        let earlier = super::OwnedRunning(engine.clone(), project.clone());
        assert_eq!(engine.start_analysis(&project, settings.clone()).unwrap_err().code(), "alreadyRunning");
        engine.cancel_analysis(&project);
        let ends = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            drop(earlier);
        });
        engine.start_analysis(&project, settings).unwrap();
        ends.join().unwrap();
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
                        cull_analysis::EmbeddingSpace::Siglip2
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
            .chain(
                self.assets
                    .iter()
                    .filter(|a| self.assessments.get(&a.id).map(|x| x.verdict) == Some(cull_types::Verdict::Alternate)),
            )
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
        self.assets.iter().filter(|a| self.analyses.get(&a.id).is_some_and(|r| r.metrics.is_some())).count() as u32
    }

    pub(crate) fn counts(&self) -> DecisionCounts {
        let mut c = DecisionCounts::default();
        for a in &self.assets {
            let Some(assessment) = self.assessments.get(&a.id) else {
                continue;
            };
            if self.analyses.get(&a.id).is_none_or(|r| r.metrics.is_none()) {
                continue;
            }
            let default_mark = UserMark::default();
            c.add(final_decision(Some(assessment.verdict), self.marks.get(&a.id).unwrap_or(&default_mark)));
        }
        c
    }
}

/// Keeps `dir` under `limit` bytes; `keep` was just written.
fn drop_oldest(dir: &Path, keep: &Path, limit: u64) {
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), e.path()))
        })
        .collect();
    files.sort();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    for (_, size, path) in files.iter().filter(|f| f.2 != keep) {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
}

struct OwnedRunning(Arc<Engine>, String);

impl Drop for OwnedRunning {
    fn drop(&mut self) {
        self.0.running.lock().remove(&self.1);
        self.0.run_ended.notify_all();
    }
}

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
const CANCELLED_RUN_ENDS: Duration = Duration::from_secs(60);
/// Photos at the size of a screen (about 1 MB) and full-size previews of RAW, TIFF and PNG photos; the oldest go first.
const LARGE_PREVIEWS_DIR: &str = "large";
const LARGE_PREVIEWS_BYTES: u64 = 4 << 30;
const SCREEN_EDGE: u32 = 2560;
/// A JPEG this small is shown as it is.
const SMALL_JPEG_BYTES: u64 = 2 << 20;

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
    run_ended: Condvar,
    pub(crate) settings: RwLock<settings::AppSettings>,
    pub(crate) exports: AtomicUsize,
    pub(crate) pack: modelpack::PackManager,
    worker_override: RwLock<Option<usize>>,
}

pub(crate) fn log_failure(what: &str, result: Result<()>) {
    if let Err(e) = result {
        log::warn!("{what}: {e}");
    }
}

impl Engine {
    fn open_base(config: EngineConfig) -> Result<Arc<Engine>> {
        std::fs::create_dir_all(&config.cache_dir).map_err(|e| EngineError::io(&config.cache_dir, e))?;
        let store = Store::open(&config.data_dir.join("library.sqlite"))?;
        let settings = settings::AppSettings::load(&store, &config.cache_dir);
        let pack = modelpack::PackManager::new(config.models_dir.clone());
        Ok(Arc::new(Engine {
            pack,
            worker_override: RwLock::new(None),
            config,
            store: Mutex::new(store),
            models: RwLock::new(None),
            models_error: RwLock::new(None),
            models_ready: (Mutex::new(false), Condvar::new()),
            states: Mutex::new(HashMap::new()),
            state_lru: Mutex::new(VecDeque::new()),
            cache_bytes: Mutex::new(None),
            running: Mutex::new(HashMap::new()),
            run_ended: Condvar::new(),
            exports: AtomicUsize::new(0),
            settings: RwLock::new(settings),
        }))
    }

    pub fn open(config: EngineConfig) -> Result<Arc<Engine>> {
        let engine = Self::open_base(config)?;
        engine.init_model_pack();
        engine.load_models_at_launch();
        Ok(engine)
    }

    pub fn open_deferred(config: EngineConfig) -> Result<Arc<Engine>> {
        let engine = Self::open_base(config)?;
        engine.init_model_pack();
        let bg = engine.clone();
        let spawned = std::thread::Builder::new().name("models-load".into()).spawn(move || bg.load_models_at_launch());
        if let Err(e) = spawned {
            log::warn!("cannot spawn background model loader ({e}); loading synchronously");
            engine.load_models_at_launch();
        }
        Ok(engine)
    }

    fn load_models_at_launch(&self) {
        self.reload_models();
        let (lock, cvar) = &self.models_ready;
        *lock.lock() = true;
        cvar.notify_all();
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

    pub(crate) fn ml_options(&self) -> cull_ml::RuntimeOptions {
        let acceleration = if self.settings.read().acceleration == settings::AccelerationSetting::Cpu {
            cull_ml::Acceleration::CpuOnly
        } else {
            cull_ml::Acceleration::Auto
        };
        cull_ml::RuntimeOptions {
            acceleration,
            // The models may sit in a read-only or signed folder.
            checksum_cache_dir: Some(self.config.data_dir.clone()),
            memory_bytes: system::total_memory_bytes(),
            ..Default::default()
        }
    }

    pub fn worker_threads(&self) -> usize {
        self.worker_override.read().unwrap_or_else(|| self.settings.read().worker_threads()).clamp(1, 64)
    }

    pub fn set_worker_threads(&self, n: Option<usize>) {
        *self.worker_override.write() = n.filter(|&n| n > 0);
    }

    /// False when the models are not all downloaded or do not load.
    pub fn reload_models(&self) -> bool {
        self.release_maximum_models();
        if !self.pack.complete() {
            *self.models.write() = None;
            *self.models_error.write() = Some("the AI models are not downloaded yet".into());
            return false;
        }
        let opts = self.ml_options();
        match cull_ml::ModelSet::load(&self.config.models_dir, &opts) {
            Ok(m) => {
                let m = Arc::new(m);
                *self.models.write() = Some(m.clone());
                *self.models_error.write() = None;
                let workers = self.worker_threads();
                let spawned =
                    std::thread::Builder::new().name("models-prepare".into()).spawn(move || m.prepare(workers));
                if let Err(e) = spawned {
                    log::warn!("cannot prepare the models in the background: {e}");
                }
                true
            }
            Err(e) => {
                log::warn!("models unavailable: {e}");
                *self.models.write() = None;
                *self.models_error.write() = Some(e.to_string());
                self.pack_load_failed(e, "load");
                false
            }
        }
    }

    pub fn models(&self) -> Option<Arc<cull_ml::ModelSet>> {
        self.ensure_models_loaded();
        self.models.read().clone()
    }

    /// Known before the models are downloaded: the choice of a precision depends on it.
    pub fn accelerator(&self) -> String {
        let models = self.models();
        models.map_or_else(|| cull_ml::accelerator(self.ml_options().acceleration).into(), |m| m.accelerator())
    }

    /// Waits for the load at launch: the app asks only once, and "not yet" would stay on screen.
    pub fn models_status(&self) -> (cull_ml::Capabilities, Option<String>) {
        self.ensure_models_loaded();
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

    /// The library stores full thumbnail paths; a portable copy may have moved since.
    fn relocated_thumb(&self, project_id: &str, stored: &Path) -> Option<PathBuf> {
        Some(self.project_cache_dir(project_id).join(stored.file_name()?))
    }

    pub(crate) fn project_cache_dir(&self, project_id: &str) -> PathBuf {
        self.config.cache_dir.join(project_id)
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectSummary>> {
        let rows = self.store.lock().projects()?;
        rows.iter().map(|p| self.summary(p)).collect()
    }

    pub fn open_folder(&self, path: &Path, recursive: bool) -> Result<ProjectSummary> {
        let root = std::fs::canonicalize(path).map_err(|_| EngineError::FolderNotFound(path.display().to_string()))?;
        if !root.is_dir() {
            return Err(EngineError::FolderNotFound(root.display().to_string()));
        }
        let key = root.to_string_lossy().to_string();
        let id = sha1_hex(&key.to_lowercase())[..16].to_string();
        if self.is_running(&id) {
            return Err(EngineError::AlreadyRunning);
        }
        let assets = self.scan_project(&id, &root, recursive)?;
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
        let untouched = row.analyzed_at.is_none() && state.lock().analyses.is_empty() && !self.is_running(&id);
        drop(state);
        if untouched && row.settings != defaults {
            row.settings = defaults;
            self.store.lock().upsert_project(&row)?;
        }
        self.summary(&row)
    }

    pub(crate) fn scan_project(&self, project_id: &str, root: &Path, recursive: bool) -> Result<Vec<PhotoAsset>> {
        let opts = cull_decode::ScanOptions { recursive, ..Default::default() };
        let mut assets = cull_decode::scan_folder(root, &opts)?;
        let known = self.store.lock().known_photos(project_id)?;
        let moved = moved_photos(root, recursive, &assets, known);
        if !moved.is_empty() {
            let paths: HashSet<&Path> = moved.iter().map(|a| a.primary.path.as_path()).collect();
            assets.retain(|a| !paths.contains(a.primary.path.as_path()));
            assets.extend(moved);
        }
        Ok(assets)
    }

    pub fn remove_project(&self, project_id: &str) -> Result<()> {
        self.cancel_analysis(project_id);
        self.save_automatic_backup(project_id)?;
        self.store.lock().delete_project(project_id)?;
        self.states.lock().remove(project_id);
        self.state_lru.lock().retain(|k| k != project_id);
        let dir = self.project_cache_dir(project_id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| EngineError::io(&dir, e))?;
        }
        let of_project = format!("{project_id}.");
        for file in std::fs::read_dir(self.config.cache_dir.join(LARGE_PREVIEWS_DIR)).into_iter().flatten().flatten() {
            if file.file_name().to_string_lossy().starts_with(&of_project) {
                std::fs::remove_file(file.path()).map_err(|e| EngineError::io(&file.path(), e))?;
            }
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
        let relocated = analyses.into_iter().map(|mut a| {
            a.thumb_path = a.thumb_path.and_then(|p| self.relocated_thumb(project_id, &p));
            (a.photo_id.clone(), a)
        });
        let mut state = ProjectState {
            assets,
            analyses: relocated.collect(),
            marks: marks.into_iter().collect(),
            ..Default::default()
        };
        state.decide(&row.settings, row.target_count);
        let cached = state.cached_summary();
        self.cache_summary(project_id, &cached);
        let state = Arc::new(Mutex::new(state));
        self.states.lock().insert(project_id.to_string(), state.clone());
        self.touch_state_lru(project_id);
        Ok(state)
    }

    fn cache_summary(&self, project_id: &str, summary: &CachedSummary) {
        log_failure("project summary not cached", self.store.lock().save_project_summary(project_id, Some(summary)));
    }

    fn summary_from_cached(&self, p: &ProjectRow, c: &CachedSummary) -> ProjectSummary {
        let cover =
            c.cover_thumb_path.as_ref().and_then(|path| self.relocated_thumb(&p.id, path)).filter(|path| path.exists());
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
            cover_thumb_url: cover.map(|path| self.url_for(&path)),
            counts: c.counts,
            settings: p.settings.clone(),
            precision: p.precision,
            target_count: p.target_count,
            reviewer_a: p.reviewer_a.clone(),
            reviewer_b: p.reviewer_b.clone(),
            scene_labels: p.scene_labels.clone(),
        }
    }

    fn summary(&self, p: &ProjectRow) -> Result<ProjectSummary> {
        let existing = self.states.lock().get(&p.id).cloned();
        if let Some(state) = existing {
            let cached = state.lock().cached_summary();
            self.cache_summary(&p.id, &cached);
            return Ok(self.summary_from_cached(p, &cached));
        }
        if let Some(cached) = &p.summary {
            return Ok(self.summary_from_cached(p, cached));
        }
        let state = self.state(&p.id)?;
        let cached = state.lock().cached_summary();
        self.cache_summary(&p.id, &cached);
        Ok(self.summary_from_cached(p, &cached))
    }

    pub fn update_project_meta(&self, project_id: &str, patch: ProjectMetaPatch) -> Result<ProjectSummary> {
        let mut row = self.project_row(project_id)?;
        let target_changed = patch.target_count.is_some();
        if let Some(target) = patch.target_count {
            row.target_count = target.filter(|&n| n > 0);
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
            let index: HashMap<&str, usize> = st.assets.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
            let mut staged: HashMap<&str, UserMark> = HashMap::with_capacity(photo_ids.len());
            let mut changed = Vec::with_capacity(photo_ids.len());
            let mut positions = Vec::with_capacity(photo_ids.len());
            for id in photo_ids {
                let Some(&pos) = index.get(id.as_str()) else {
                    return Err(EngineError::PhotoNotFound(id.clone()));
                };
                let mark = staged.entry(id.as_str()).or_insert_with(|| st.marks.get(id).cloned().unwrap_or_default());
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
        self.cache_summary(project_id, &cached);
        Ok(views)
    }

    pub fn is_running(&self, project_id: &str) -> bool {
        self.running.lock().contains_key(project_id)
    }

    pub fn busy(&self) -> bool {
        !self.running.lock().is_empty() || self.exports.load(Ordering::SeqCst) > 0 || self.pack.is_busy()
    }

    pub fn start_analysis(self: &Arc<Self>, project_id: &str, settings: CullSettings) -> Result<()> {
        self.start_analysis_with_options(project_id, settings, false)
    }

    pub fn start_analysis_with_options(
        self: &Arc<Self>,
        project_id: &str,
        settings: CullSettings,
        fresh: bool,
    ) -> Result<()> {
        let cancel = {
            let mut running = self.running.lock();
            let deadline = Instant::now() + CANCELLED_RUN_ENDS;
            while let Some(earlier) = running.get(project_id) {
                // A cancelled run still finishes the photos it holds: wait for it.
                let cancelled = earlier.load(Ordering::Relaxed);
                if !cancelled || self.run_ended.wait_until(&mut running, deadline).timed_out() {
                    return Err(EngineError::AlreadyRunning);
                }
            }
            let flag = Arc::new(AtomicBool::new(false));
            running.insert(project_id.to_string(), flag.clone());
            flag
        };
        let running_guard = OwnedRunning(self.clone(), project_id.to_string());
        let mut row = self.project_row(project_id)?;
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
                let job = AnalysisJob { engine: &engine, project: row, cancel };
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

    pub fn analyze_blocking(self: &Arc<Self>, project_id: &str, settings: CullSettings) -> Result<AnalysisSummary> {
        let mut row = self.project_row(project_id)?;
        row.settings = settings;
        self.store.lock().upsert_project(&row)?;
        let job = AnalysisJob { engine: self, project: row, cancel: Arc::new(AtomicBool::new(false)) };
        job.run()
    }

    /// The photo at the size of a screen, or in all its pixels when `full` (to zoom in). A camera JPEG weighs 15 MB:
    /// on a NAS it takes a second to arrive and to decode, so the screen gets a copy kept on this computer.
    pub fn large_preview_path(&self, project_id: &str, photo_id: &str, full: bool) -> Result<PathBuf> {
        let state = self.state(project_id)?;
        let asset = state
            .lock()
            .assets
            .iter()
            .find(|a| a.id == photo_id)
            .cloned()
            .ok_or_else(|| EngineError::PhotoNotFound(photo_id.to_string()))?;
        let is_jpeg = asset.primary.kind == FileKind::Jpeg;
        if is_jpeg && (full || asset.primary.size <= SMALL_JPEG_BYTES) {
            return Ok(asset.primary.path.clone());
        }
        // The date is in the name: an edited photo gets a new preview, and the window a new address.
        let modified_ms = std::fs::metadata(&asset.primary.path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(asset.primary.modified_ms, |d| d.as_millis() as i64);
        let dir = self.config.cache_dir.join(LARGE_PREVIEWS_DIR);
        let size = if full { "" } else { ".screen" };
        let cached = dir.join(format!("{project_id}.{photo_id}.{modified_ms}{size}.jpg"));
        if cached.exists() {
            // Used now: the copies left unused for the longest go first.
            let file = std::fs::File::options().write(true).open(&cached);
            let dated = file.and_then(|f| f.set_modified(std::time::SystemTime::now()));
            log_failure("preview date not updated", dated.map_err(|e| EngineError::io(&cached, e)));
            return Ok(cached);
        }
        let bytes = if full {
            cull_decode::best_jpeg_bytes(&asset.primary)
        } else {
            cull_decode::screen_jpeg(&asset.primary, SCREEN_EDGE, 88)
        };
        let bytes = match bytes {
            Ok(b) => b,
            Err(_) if is_jpeg => return Ok(asset.primary.path.clone()),
            Err(e) => match asset.companions.iter().find(|c| c.kind == FileKind::Jpeg) {
                Some(twin) => return Ok(twin.path.clone()),
                None => return Err(e.into()),
            },
        };
        pipeline::write_atomic(&cached, &bytes)?;
        drop_oldest(&dir, &cached, LARGE_PREVIEWS_BYTES);
        self.invalidate_cache_size();
        Ok(cached)
    }

    pub fn large_preview(&self, project_id: &str, photo_id: &str, full: bool) -> Result<String> {
        Ok(self.url_for(&self.large_preview_path(project_id, photo_id, full)?))
    }

    pub fn search(&self, project_id: &str, query: &str) -> Result<Vec<SearchHit>> {
        let query = query::rephrase(query);
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let models = self.models().ok_or(EngineError::SearchUnavailable)?;
        if !models.capabilities().text_search {
            return Err(EngineError::SearchUnavailable);
        }
        let q = models.embed_text(&query)?;
        let state = self.state(project_id)?;
        let st = state.lock();
        let mut hits: Vec<SearchHit> = st
            .assets
            .iter()
            .filter_map(|a| {
                let row = st.analyses.get(&a.id).filter(|row| models.searches(&row.models))?;
                let score = row.search_embedding.as_ref()?.iter().zip(&q).map(|(x, y)| x * y).sum::<f32>();
                Some(SearchHit { photo_id: a.id.clone(), score })
            })
            .collect();
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        // The best hit sits ~0.08 above the usual photo: a band below it, not an absolute threshold.
        if let Some(best) = hits.first().map(|h| h.score) {
            hits.retain(|h| h.score >= best - 0.05);
        }
        hits.truncate(500);
        Ok(hits)
    }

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

    pub fn clear_cache(&self) -> Result<()> {
        if !self.running.lock().is_empty() {
            return Err(EngineError::AlreadyRunning);
        }
        let dir = &self.config.cache_dir;
        if dir.exists() {
            for e in std::fs::read_dir(dir).map_err(|e| EngineError::io(dir, e))?.flatten() {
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
