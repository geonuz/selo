mod disk;
mod download;

pub use self::disk::free_space;
use self::download::{custom_base_url, Stop, Urls};
use crate::redact::redact;
use crate::{log_failure, Engine, EngineError, Result};
use cull_ml::{MaximumModels, MaximumText, PackFile};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const READY_KEY: &str = "model_pack.maximum";
const FAILED_KEY: &str = "model_pack.maximum.failed";
const CHECKSUMS_KEY: &str = "model_pack.maximum.sha256";
type Checksums = std::collections::BTreeMap<String, String>;
const DISK_MARGIN: u64 = 256 * 1024 * 1024;
const EMIT_EVERY: Duration = Duration::from_millis(250);
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ModelPackState {
    Absent,
    #[serde(rename_all = "camelCase")]
    Downloading {
        received_bytes: u64,
        total_bytes: u64,
        bytes_per_second: Option<f64>,
    },
    Preparing {
        progress: f32,
    },
    Ready,
    #[serde(rename_all = "camelCase")]
    Failed {
        code: String,
        message: String,
        received_bytes: u64,
        total_bytes: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPack {
    pub id: &'static str,
    pub size_bytes: u64,
    pub disk_bytes: u64,
    pub free_bytes: Option<u64>,
    pub state: ModelPackState,
}

pub(crate) struct PackManager {
    dir: PathBuf,
    files: Vec<PackFile>,
    state: Mutex<ModelPackState>,
    cancel: AtomicBool,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
    last_emit: Mutex<Option<Instant>>,
    models: Mutex<Option<Arc<MaximumModels>>>,
    text: Mutex<Option<Arc<MaximumText>>>,
    retry_delay: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    size: u64,
    mtime_ns: u128,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckFailure {
    stamps: std::collections::BTreeMap<String, Stamp>,
    app_version: String,
    model: Option<String>,
    message: String,
}

fn stamp(path: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    let mtime_ns = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(Stamp { size: m.len(), mtime_ns })
}

fn part_path(dir: &Path, f: &PackFile) -> PathBuf {
    dir.join(format!("{}.part", f.file))
}

impl PackManager {
    pub(crate) fn new(dir: PathBuf) -> PackManager {
        PackManager {
            dir,
            files: cull_ml::maximum_pack_files(),
            state: Mutex::new(ModelPackState::Absent),
            cancel: AtomicBool::new(false),
            worker: Mutex::new(None),
            last_emit: Mutex::new(None),
            models: Mutex::new(None),
            text: Mutex::new(None),
            retry_delay: Duration::from_secs(2),
        }
    }

    fn total(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    fn received(&self) -> u64 {
        self.files
            .iter()
            .map(|f| match stamp(&self.dir.join(&f.file)) {
                Some(s) if s.size == f.size => f.size,
                _ => stamp(&part_path(&self.dir, f)).map(|s| s.size.min(f.size)).unwrap_or(0),
            })
            .sum()
    }

    fn complete(&self) -> bool {
        self.files.iter().all(|f| stamp(&self.dir.join(&f.file)).is_some_and(|s| s.size == f.size))
    }

    fn stamps(&self) -> Option<std::collections::BTreeMap<String, Stamp>> {
        let mut out = std::collections::BTreeMap::new();
        for f in &self.files {
            match stamp(&self.dir.join(&f.file)) {
                Some(s) if s.size == f.size => {
                    out.insert(f.file.clone(), s);
                }
                _ => return None,
            }
        }
        Some(out)
    }

    fn is_ready(&self) -> bool {
        matches!(*self.state.lock(), ModelPackState::Ready)
    }

    pub(crate) fn is_busy(&self) -> bool {
        matches!(*self.state.lock(), ModelPackState::Downloading { .. } | ModelPackState::Preparing { .. })
    }
}

impl Engine {
    pub fn model_pack(&self) -> ModelPack {
        let p = &self.pack;
        let size = p.total();
        ModelPack {
            id: "maximum",
            size_bytes: size,
            disk_bytes: size,
            free_bytes: free_space(&p.dir),
            state: p.state.lock().clone(),
        }
    }

    pub fn maximum_ready(&self) -> bool {
        self.pack.is_ready()
    }

    fn set_pack_state(&self, state: ModelPackState, throttle: bool) {
        let p = &self.pack;
        {
            let mut s = p.state.lock();
            if *s == state {
                return;
            }
            // A chunk read just before a pause must not undo it.
            if matches!(state, ModelPackState::Downloading { .. })
                && matches!(*s, ModelPackState::Failed { .. })
                && p.cancel.load(Ordering::SeqCst)
            {
                return;
            }
            *s = state;
        }
        let now = Instant::now();
        {
            let mut last = p.last_emit.lock();
            if throttle && last.is_some_and(|t| now.duration_since(t) < EMIT_EVERY) {
                return;
            }
            *last = Some(now);
        }
        if let Ok(v) = serde_json::to_value(self.model_pack()) {
            self.events().emit("model-pack", v);
        }
    }

    fn pack_failed(&self, code: &str, message: String) {
        self.pack_failed_on("download", code, None, message)
    }

    fn pack_failed_on(&self, stage: &str, code: &str, model: Option<&str>, message: String) {
        let message = redact(&message);
        let (received, total) = (self.pack.received(), self.pack.total());
        log::warn!("Maximum pack: {stage}: {code} ({}): {message}", model.unwrap_or("-"));
        self.set_pack_state(
            ModelPackState::Failed { code: code.into(), message, received_bytes: received, total_bytes: total },
            false,
        );
    }

    fn check_failure(&self) -> Option<CheckFailure> {
        let mut f: CheckFailure = self.kv_get(FAILED_KEY).ok().flatten().and_then(|j| serde_json::from_str(&j).ok())?;
        f.message = redact(&f.message);
        Some(f)
    }

    /// The checksum of each file of the last pack that was ready.
    fn known_checksums(&self) -> Checksums {
        self.kv_get(CHECKSUMS_KEY).ok().flatten().and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
    }

    /// Files of an earlier pack that this version no longer uses.
    fn stale_pack_files(&self) -> Vec<String> {
        let p = &self.pack;
        let unused = |name: &String| p.files.iter().all(|f| f.file != *name) && p.dir.join(name).is_file();
        self.known_checksums().into_keys().filter(unused).collect()
    }

    fn remove_pack_file(&self, name: &str) {
        match std::fs::remove_file(self.pack.dir.join(name)) {
            Ok(()) => log::info!("Maximum pack: removed {name} (no longer used)"),
            Err(e) => log::warn!("Maximum pack: cannot remove {name}: {}", redact(&e.to_string())),
        }
    }

    fn remove_stale_pack_files(&self) {
        for name in self.stale_pack_files() {
            self.remove_pack_file(&name);
            let _ = std::fs::remove_file(self.pack.dir.join(format!("{name}.part")));
        }
    }

    /// Removes the files whose model was replaced under the same name by this
    /// version of the app: their size alone may not tell.
    fn remove_replaced_pack_files(&self) {
        let mut known = self.known_checksums();
        let replaced: Vec<&PackFile> =
            self.pack.files.iter().filter(|f| known.get(&f.file).is_some_and(|sha| *sha != f.sha256)).collect();
        if replaced.is_empty() {
            return;
        }
        for f in replaced {
            self.remove_pack_file(&f.file);
            known.remove(&f.file);
        }
        self.save_checksums(&known);
    }

    fn save_checksums(&self, checksums: &Checksums) {
        if let Ok(j) = serde_json::to_string(checksums) {
            log_failure("model pack state not saved", self.kv_set(CHECKSUMS_KEY, &j));
        }
    }

    pub(crate) fn init_model_pack(self: &Arc<Self>) {
        let p = &self.pack;
        self.remove_replaced_pack_files();
        let older_pack = !self.stale_pack_files().is_empty();
        let stored: Option<std::collections::BTreeMap<String, Stamp>> =
            self.kv_get(READY_KEY).ok().flatten().and_then(|j| serde_json::from_str(&j).ok());
        // Early builds marked the pack ready without the files they could not download.
        let older_pack = older_pack || stored.is_some();
        let state = if p.complete() {
            let stamps = p.stamps();
            let failure =
                self.check_failure().filter(|f| Some(&f.stamps) == stamps.as_ref() && f.app_version == APP_VERSION);
            if stored.is_some() && stored == stamps {
                self.remove_stale_pack_files();
                ModelPackState::Ready
            } else if let Some(f) = failure {
                ModelPackState::Failed {
                    code: "checkFailed".into(),
                    message: f.message,
                    received_bytes: p.total(),
                    total_bytes: p.total(),
                }
            } else {
                *p.state.lock() = ModelPackState::Preparing { progress: 0.0 };
                let engine = self.clone();
                self.spawn_pack_worker(move || engine.prepare_model_pack());
                return;
            }
        } else {
            let received = p.received();
            if older_pack {
                ModelPackState::Failed {
                    code: "updateRequired".into(),
                    message: "the Maximum pack of an older version needs new files".into(),
                    received_bytes: received,
                    total_bytes: p.total(),
                }
            } else if received > 0 {
                ModelPackState::Failed {
                    code: "cancelled".into(),
                    message: "download paused".into(),
                    received_bytes: received,
                    total_bytes: p.total(),
                }
            } else {
                ModelPackState::Absent
            }
        };
        *p.state.lock() = state;
    }

    fn spawn_pack_worker(&self, f: impl FnOnce() + Send + 'static) {
        let mut worker = self.pack.worker.lock();
        if worker.as_ref().is_some_and(|h| !h.is_finished()) {
            return;
        }
        let job = move || {
            let _awake = crate::system::KeepAwake::new("selo: Maximum precision models");
            f()
        };
        match std::thread::Builder::new().name("model-pack".into()).spawn(job) {
            Ok(h) => *worker = Some(h),
            Err(e) => log::error!("cannot start the Maximum pack worker: {e}"),
        }
    }

    pub(crate) fn model_urls(&self) -> Urls {
        if let Some(base) = custom_base_url() {
            return self.pack.files.iter().map(|f| (f.file.clone(), format!("{base}/{}", f.file))).collect();
        }
        let mut urls = Urls::new();
        for f in &self.pack.files {
            if let Some(url) = &f.url {
                urls.insert(f.file.clone(), url.clone());
            }
        }
        urls
    }

    pub fn download_model_pack(self: &Arc<Self>) -> Result<()> {
        let p = &self.pack;
        match *p.state.lock() {
            ModelPackState::Ready | ModelPackState::Downloading { .. } | ModelPackState::Preparing { .. } => {
                return Ok(())
            }
            _ => {}
        }
        {
            // A cancelled download winding down (one read at most): wait for
            // it, then resume.
            let mut worker = p.worker.lock();
            if let Some(h) = worker.take() {
                if !h.is_finished() && !p.cancel.load(Ordering::SeqCst) {
                    *worker = Some(h);
                    return Ok(());
                }
                let _ = h.join();
            }
        }
        p.cancel.store(false, Ordering::SeqCst);
        std::fs::create_dir_all(&p.dir).map_err(|e| EngineError::io(&p.dir, e))?;
        if let Some(failure) = self.check_failure() {
            if let Some(f) = failure.model.as_deref().and_then(|id| p.files.iter().find(|f| f.id == id)) {
                log::info!("Maximum pack: downloading {} again after its failed check", f.file);
                let _ = std::fs::remove_file(p.dir.join(&f.file));
            }
            log_failure("model pack state not saved", self.kv_delete(FAILED_KEY));
        }
        let (received, total) = (p.received(), p.total());
        let needed = total.saturating_sub(received) + DISK_MARGIN;
        if let Some(free) = free_space(&p.dir) {
            if free < needed {
                self.pack_failed("diskFull", format!("{needed} bytes needed, {free} free"));
                return Err(EngineError::DiskFull { needed, free });
            }
        }
        let missing = p.files.iter().any(|f| stamp(&p.dir.join(&f.file)).is_none_or(|s| s.size != f.size));
        let urls = if missing { self.model_urls() } else { Urls::new() };
        let unoffered = p
            .files
            .iter()
            .find(|f| stamp(&p.dir.join(&f.file)).is_none_or(|s| s.size != f.size) && !urls.contains_key(&f.file));
        if let Some(f) = unoffered {
            let message = format!("no download URL for {} on this processor ({})", f.file, cull_ml::arch());
            self.pack_failed_on("download", "unsupported", Some(&f.id), message.clone());
            return Err(EngineError::Remote { code: "unsupported".into(), message });
        }
        self.set_pack_state(
            ModelPackState::Downloading { received_bytes: received, total_bytes: total, bytes_per_second: None },
            false,
        );
        let engine = self.clone();
        self.spawn_pack_worker(move || match engine.download_files(&urls) {
            Ok(()) => engine.prepare_model_pack(),
            Err(Stop::Cancelled) => engine.pack_failed("cancelled", "download paused".into()),
            Err(Stop::Failed { code, message, model }) => {
                engine.pack_failed_on("download", code, model.as_deref(), message)
            }
        });
        Ok(())
    }

    pub fn cancel_model_pack(&self) -> ModelPack {
        let p = &self.pack;
        let downloading = matches!(*p.state.lock(), ModelPackState::Downloading { .. });
        p.cancel.store(true, Ordering::SeqCst);
        if downloading {
            self.pack_failed("cancelled", "download paused".into());
        }
        self.model_pack()
    }

    pub fn remove_model_pack(&self) -> Result<ModelPack> {
        let p = &self.pack;
        p.cancel.store(true, Ordering::SeqCst);
        if let Some(h) = p.worker.lock().take() {
            let _ = h.join();
        }
        *p.models.lock() = None;
        *p.text.lock() = None;
        if p.dir.exists() {
            std::fs::remove_dir_all(&p.dir).map_err(|e| EngineError::io(&p.dir, e))?;
        }
        self.kv_delete(READY_KEY)?;
        self.kv_delete(FAILED_KEY)?;
        self.kv_delete(CHECKSUMS_KEY)?;
        self.set_pack_state(ModelPackState::Absent, false);
        Ok(self.model_pack())
    }

    fn prepare_model_pack(&self) {
        let p = &self.pack;
        self.set_pack_state(ModelPackState::Preparing { progress: 0.0 }, false);
        let opts = self.ml_options();
        let models = match MaximumModels::load(&p.dir, &opts) {
            Ok(m) => m,
            Err(e) => return self.pack_load_failed(e, "prepare"),
        };
        self.set_pack_state(ModelPackState::Preparing { progress: 0.5 }, false);
        let check = models.check(&|f| self.set_pack_state(ModelPackState::Preparing { progress: 0.5 + 0.5 * f }, true));
        drop(models);
        if let Err(e) = check {
            return self.pack_check_failed(e, "prepare");
        }
        log_failure("model pack state not saved", self.kv_delete(FAILED_KEY));
        if let Some(stamps) = p.stamps() {
            if let Ok(j) = serde_json::to_string(&stamps) {
                log_failure("model pack state not saved", self.kv_set(READY_KEY, &j));
            }
        }
        self.remove_stale_pack_files();
        self.save_checksums(&p.files.iter().map(|f| (f.file.clone(), f.sha256.clone())).collect());
        self.set_pack_state(ModelPackState::Ready, false);
    }

    fn pack_load_failed(&self, e: cull_ml::MlError, stage: &str) {
        let p = &self.pack;
        match &e {
            cull_ml::MlError::Checksum(file) => {
                let name = file.split(" (").next().unwrap_or(file);
                let model = p.files.iter().find(|f| f.file == name).map(|f| {
                    let _ = std::fs::remove_file(p.dir.join(&f.file));
                    f.id.as_str()
                });
                log_failure("model pack state not saved", self.kv_delete(READY_KEY));
                self.pack_failed_on(stage, "checksum", model, e.to_string())
            }
            cull_ml::MlError::MissingModel(_) => {
                log_failure("model pack state not saved", self.kv_delete(READY_KEY));
                self.pack_failed_on(stage, "notFound", None, e.to_string())
            }
            cull_ml::MlError::Pack { .. } => self.pack_check_failed(e, stage),
            _ => self.pack_failed_on(stage, "internal", None, e.to_string()),
        }
    }

    fn pack_check_failed(&self, e: cull_ml::MlError, stage: &str) {
        let model = match &e {
            cull_ml::MlError::Pack { model, .. } => Some(model.clone()),
            _ => None,
        };
        let message = redact(&e.to_string());
        log_failure("model pack state not saved", self.kv_delete(READY_KEY));
        if let Some(stamps) = self.pack.stamps() {
            let failure = CheckFailure {
                stamps,
                app_version: APP_VERSION.into(),
                model: model.clone(),
                message: message.clone(),
            };
            if let Ok(j) = serde_json::to_string(&failure) {
                log_failure("model pack state not saved", self.kv_set(FAILED_KEY, &j));
            }
        }
        self.pack_failed_on(stage, "checkFailed", model.as_deref(), message)
    }

    pub(crate) fn maximum_models(&self) -> Option<Arc<MaximumModels>> {
        if !self.pack.is_ready() {
            return None;
        }
        let mut slot = self.pack.models.lock();
        if let Some(m) = slot.as_ref() {
            return Some(m.clone());
        }
        match MaximumModels::load(&self.pack.dir, &self.ml_options()) {
            Ok(m) => {
                let m = Arc::new(m);
                *slot = Some(m.clone());
                Some(m)
            }
            Err(e) => {
                drop(slot);
                self.pack_load_failed(e, "load");
                None
            }
        }
    }

    pub(crate) fn release_maximum_models(&self) {
        *self.pack.models.lock() = None;
    }

    pub(crate) fn maximum_text(&self) -> Option<Arc<MaximumText>> {
        if !self.pack.is_ready() {
            return None;
        }
        let mut slot = self.pack.text.lock();
        if let Some(t) = slot.as_ref() {
            return Some(t.clone());
        }
        match MaximumText::load(&self.pack.dir, &self.ml_options()) {
            Ok(t) => {
                let t = Arc::new(t);
                *slot = Some(t.clone());
                Some(t)
            }
            Err(e) => {
                log::warn!("Maximum pack text tower: {}", redact(&e.to_string()));
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::download::ATTEMPTS_PER_FILE;
    use super::*;
    use std::io::Write;

    #[test]
    fn states_serialise_as_the_contract() {
        let v = serde_json::to_value(ModelPackState::Downloading {
            received_bytes: 5,
            total_bytes: 9,
            bytes_per_second: None,
        })
        .unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "status": "downloading", "receivedBytes": 5, "totalBytes": 9, "bytesPerSecond": null })
        );
        let v = serde_json::to_value(ModelPackState::Failed {
            code: "cancelled".into(),
            message: "m".into(),
            received_bytes: 1,
            total_bytes: 2,
        })
        .unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "status": "failed", "code": "cancelled", "message": "m", "receivedBytes": 1, "totalBytes": 2 })
        );
        assert_eq!(serde_json::to_value(ModelPackState::Preparing { progress: 0.5 }).unwrap()["progress"], 0.5);
        assert_eq!(serde_json::to_value(ModelPackState::Absent).unwrap(), serde_json::json!({ "status": "absent" }));
        let pack =
            ModelPack { id: "maximum", size_bytes: 3, disk_bytes: 3, free_bytes: None, state: ModelPackState::Ready };
        let v = serde_json::to_value(pack).unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "id": "maximum", "sizeBytes": 3, "diskBytes": 3, "freeBytes": null, "state": { "status": "ready" } })
        );
    }

    #[test]
    fn free_space_is_known_here() {
        assert!(free_space(&std::env::temp_dir().join("does/not/exist")).is_some_and(|b| b > 0));
    }

    #[test]
    fn pack_files_come_from_the_manifest() {
        let p = PackManager::new(PathBuf::from("/tmp/x/models/maximum"));
        assert_eq!(p.files.len(), 5);
        assert!(p.total() > 700_000_000);
        assert!(p.dir.ends_with("models/maximum"));
    }

    struct Server {
        port: u16,
        ranges: Arc<Mutex<Vec<(String, u64)>>>,
    }

    fn serve(
        files: Vec<(&'static str, Vec<u8>)>,
        drop_once: Option<(&'static str, usize)>,
        corrupt: Option<&'static str>,
        pause: Duration,
    ) -> Server {
        use std::io::{BufRead, BufReader};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let seen = ranges.clone();
        let expired = Arc::new(Mutex::new(Vec::<String>::new()));
        let gone = expired.clone();
        let dropped = Arc::new(AtomicBool::new(false));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (files, seen, dropped, gone) = (files.clone(), seen.clone(), dropped.clone(), gone.clone());
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut out = stream;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            return;
                        }
                        let path = line.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                        let mut start = 0u64;
                        loop {
                            let mut h = String::new();
                            if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                                break;
                            }
                            if let Some(v) = h.to_ascii_lowercase().strip_prefix("range: bytes=") {
                                start = v.trim().trim_end_matches('-').split('-').next().unwrap().parse().unwrap_or(0);
                            }
                        }
                        seen.lock().push((path.clone(), start));
                        let (prefix, path) = match path.split_once('/') {
                            Some((prefix, name)) => (prefix.to_string(), name.to_string()),
                            None => (String::new(), path),
                        };
                        if gone.lock().contains(&prefix) {
                            let _ = out.write_all(b"HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\n\r\n");
                            continue;
                        }
                        let Some((_, data)) = files.iter().find(|(n, _)| *n == path) else {
                            let _ = out.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n");
                            continue;
                        };
                        let body: Vec<u8> = data[start as usize..]
                            .iter()
                            .map(|b| if corrupt == Some(path.as_str()) { !b } else { *b })
                            .collect();
                        let head = format!(
                            "HTTP/1.1 206 Partial Content\r\ncontent-length: {}\r\ncontent-range: bytes {start}-{}/{}\r\n\r\n",
                            body.len(),
                            data.len() - 1,
                            data.len()
                        );
                        let _ = out.write_all(head.as_bytes());
                        for (k, chunk) in body.chunks(8192).enumerate() {
                            if let Some((name, after)) = drop_once {
                                if name == path && k * 8192 >= after && !dropped.swap(true, Ordering::SeqCst) {
                                    if !prefix.is_empty() {
                                        gone.lock().push(prefix);
                                    }
                                    return;
                                }
                            }
                            if out.write_all(chunk).is_err() {
                                return;
                            }
                            std::thread::sleep(pause);
                        }
                    }
                });
            }
        });
        Server { port, ranges }
    }

    fn pack_file(name: &str, data: &[u8]) -> PackFile {
        PackFile {
            id: name.into(),
            file: name.into(),
            url: Some(format!("https://models.example/{name}")),
            sha256: crate::sha256_hex_for_tests(data),
            size: data.len() as u64,
        }
    }

    fn fixed(server: &Server, path: &str, files: &[&str]) -> Urls {
        files.iter().map(|f| (f.to_string(), format!("http://127.0.0.1:{}/{path}{f}", server.port))).collect()
    }

    fn engine_with(files: Vec<PackFile>) -> (tempfile::TempDir, Arc<Engine>) {
        let tmp = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(crate::EngineConfig {
            data_dir: tmp.path().join("data"),
            cache_dir: tmp.path().join("cache"),
            models_dir: tmp.path().join("no-models"),
            pack_dir: None,
            url_mapper: Arc::new(|p: &Path| p.display().to_string()),
            events: Arc::new(crate::NullSink),
        })
        .unwrap();
        let e = Arc::get_mut(&mut engine).expect("no other reference yet");
        e.pack.files = files;
        e.pack.retry_delay = Duration::from_millis(10);
        std::fs::create_dir_all(&e.pack.dir).unwrap();
        (tmp, engine)
    }

    fn data(n: usize, seed: u8) -> Vec<u8> {
        (0..n).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
    }

    #[test]
    fn an_interrupted_file_resumes_where_it_stopped() {
        let (a, b) = (data(300_000, 1), data(50_000, 2));
        let server =
            serve(vec![("a.onnx", a.clone()), ("b.onnx", b.clone())], Some(("a.onnx", 100_000)), None, Duration::ZERO);
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a), pack_file("b.onnx", &b)]);
        engine.download_files(&fixed(&server, "", &["a.onnx", "b.onnx"])).expect("download");
        let dir = &engine.pack.dir;
        assert_eq!(std::fs::read(dir.join("a.onnx")).unwrap(), a);
        assert_eq!(std::fs::read(dir.join("b.onnx")).unwrap(), b);
        assert!(!dir.join("a.onnx.part").exists());
        let ranges = server.ranges.lock().clone();
        let resumed: Vec<u64> = ranges.iter().filter(|(n, _)| n == "a.onnx").map(|r| r.1).collect();
        assert_eq!(resumed.len(), 2, "{ranges:?}");
        assert!(resumed[1] >= 90_000, "resumed from the part, not from 0: {ranges:?}");
        assert!(engine.pack.complete());
    }

    #[test]
    fn a_corrupt_file_fails_with_checksum_and_leaves_no_part() {
        let a = data(40_000, 3);
        let server = serve(vec![("a.onnx", a.clone())], None, Some("a.onnx"), Duration::ZERO);
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a)]);
        match engine.download_files(&fixed(&server, "", &["a.onnx"])) {
            Err(Stop::Failed { code: "checksum", .. }) => {}
            other => panic!("{other:?}"),
        }
        assert_eq!(server.ranges.lock().len(), ATTEMPTS_PER_FILE, "each attempt starts the file over");
        assert!(!engine.pack.dir.join("a.onnx.part").exists() && !engine.pack.dir.join("a.onnx").exists());
        let (_tmp, engine) = engine_with(vec![pack_file("zzz", &a)]);
        let before = server.ranges.lock().len();
        match engine.download_files(&fixed(&server, "", &["zzz"])) {
            Err(Stop::Failed { code: "notFound", .. }) => {}
            other => panic!("{other:?}"),
        }
        let asked: Vec<String> = server.ranges.lock()[before..].iter().map(|r| r.0.clone()).collect();
        assert_eq!(asked, ["zzz"]);
    }

    #[test]
    fn the_pack_uses_manifest_urls_without_paywall() {
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", b"a")]);
        let urls = engine.model_urls();
        assert_eq!(urls["a.onnx"], "https://models.example/a.onnx");
    }

    #[test]
    fn a_missing_file_url_is_unsupported() {
        let mut missing = pack_file("x64-only.onnx", b"b");
        missing.url = None;
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", b"a"), missing]);
        assert_eq!(engine.model_urls().len(), 1);
        let e = engine.download_model_pack().unwrap_err();
        assert_eq!(e.code(), "unsupported");
        match engine.model_pack().state {
            ModelPackState::Failed { code, message, .. } => {
                assert_eq!(code, "unsupported");
                assert!(message.contains("x64-only.onnx"), "{message}");
            }
            other => panic!("{other:?}"),
        }
        assert!(engine.pack.worker.lock().is_none(), "no download started");
    }

    fn check_failure_for(engine: &Engine, version: &str) -> CheckFailure {
        CheckFailure {
            stamps: engine.pack.stamps().unwrap(),
            app_version: version.into(),
            model: Some("b.onnx".into()),
            message: "b.onnx: wrong results (correlation 0.473 with the x64 reference, at least 0.99 expected)".into(),
        }
    }

    #[test]
    fn a_failed_check_is_not_run_again_at_each_launch() {
        let (a, b) = (data(1000, 1), data(2000, 2));
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a), pack_file("b.onnx", &b)]);
        let dir = engine.pack.dir.clone();
        std::fs::write(dir.join("a.onnx"), &a).unwrap();
        std::fs::write(dir.join("b.onnx"), &b).unwrap();
        let failure = check_failure_for(&engine, APP_VERSION);
        engine.kv_set(FAILED_KEY, &serde_json::to_string(&failure).unwrap()).unwrap();
        engine.init_model_pack();
        match engine.model_pack().state {
            ModelPackState::Failed { code, message, received_bytes, total_bytes } => {
                assert_eq!(code, "checkFailed");
                assert_eq!(message, failure.message);
                assert_eq!(received_bytes, total_bytes);
            }
            other => panic!("{other:?}"),
        }
        assert!(engine.pack.worker.lock().is_none(), "no preparation at launch");

        let older = check_failure_for(&engine, "0.0.1");
        engine.kv_set(FAILED_KEY, &serde_json::to_string(&older).unwrap()).unwrap();
        engine.init_model_pack();
        assert!(engine.pack.worker.lock().is_some(), "prepared again");
        if let Some(h) = engine.pack.worker.lock().take() {
            let _ = h.join();
        }
        assert!(matches!(engine.model_pack().state, ModelPackState::Failed { .. }));
    }

    #[test]
    fn retrying_after_a_failed_check_downloads_the_failing_model_again() {
        let (a, b) = (data(30_000, 1), data(20_000, 2));
        let server = serve(vec![("a.onnx", a.clone()), ("b.onnx", b.clone())], None, None, Duration::ZERO);
        let mut fa = pack_file("a.onnx", &a);
        let mut fb = pack_file("b.onnx", &b);
        fa.url = Some(format!("http://127.0.0.1:{}/a.onnx", server.port));
        fb.url = Some(format!("http://127.0.0.1:{}/b.onnx", server.port));
        let (_tmp, engine) = engine_with(vec![fa, fb]);
        let dir = engine.pack.dir.clone();
        std::fs::write(dir.join("a.onnx"), &a).unwrap();
        std::fs::write(dir.join("b.onnx"), &b).unwrap();
        engine.kv_set(FAILED_KEY, &serde_json::to_string(&check_failure_for(&engine, APP_VERSION)).unwrap()).unwrap();
        engine.download_model_pack().unwrap();
        if let Some(h) = engine.pack.worker.lock().take() {
            let _ = h.join();
        }
        assert_eq!(std::fs::read(dir.join("b.onnx")).unwrap(), b, "downloaded again");
        assert_eq!(engine.kv_get(FAILED_KEY).unwrap(), None, "forgotten until the next check");
    }

    const OLD_DINO: &str = "dinov2-base-int8.onnx";

    fn older_pack(b_size: u64) -> (tempfile::TempDir, Arc<Engine>, Vec<u8>) {
        let a = data(30_000, 1);
        let mut b = pack_file("b.onnx", &data(20_000, 2));
        b.size = b_size;
        let (tmp, engine) = engine_with(vec![pack_file("a.onnx", &a), b]);
        std::fs::write(engine.pack.dir.join("a.onnx"), &a).unwrap();
        std::fs::write(engine.pack.dir.join(OLD_DINO), b"1.1.0").unwrap();
        engine.save_checksums(&[(OLD_DINO.to_string(), crate::sha256_hex_for_tests(b"1.1.0"))].into());
        (tmp, engine, a)
    }

    #[test]
    fn an_older_pack_waits_for_the_photographer_and_stays_on_disk() {
        let (_tmp, engine, _) = older_pack(20_000);
        engine.settings.write().precision = cull_types::Precision::Maximum;
        engine.init_model_pack();
        match engine.model_pack().state {
            ModelPackState::Failed { code, received_bytes, total_bytes, .. } => {
                assert_eq!(code, "updateRequired");
                assert_eq!(total_bytes - received_bytes, 20_000, "what the update downloads");
            }
            other => panic!("{other:?}"),
        }
        assert!(engine.pack.worker.lock().is_none(), "nothing downloads on its own");
        assert!(engine.pack.dir.join(OLD_DINO).is_file(), "the older pack is kept");
    }

    #[test]
    fn a_failed_update_keeps_the_older_pack() {
        let a = data(30_000, 1);
        let mut b_no_url = pack_file("b.onnx", &data(20_000, 2));
        b_no_url.url = None;
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a), b_no_url]);
        std::fs::write(engine.pack.dir.join("a.onnx"), &a).unwrap();
        std::fs::write(engine.pack.dir.join(OLD_DINO), b"1.1.0").unwrap();
        engine.init_model_pack();
        assert_eq!(engine.download_model_pack().unwrap_err().code(), "unsupported");
        assert!(engine.pack.dir.join(OLD_DINO).is_file());
        let (_tmp, engine, _) = older_pack(u64::MAX / 4);
        engine.init_model_pack();
        assert_eq!(engine.download_model_pack().unwrap_err().code(), "diskFull");
        assert!(engine.pack.dir.join(OLD_DINO).is_file());
        assert!(engine.pack.worker.lock().is_none());
        let b = data(20_000, 2);
        let server = serve(vec![("b.onnx", b.clone())], None, None, Duration::ZERO);
        let mut fb = pack_file("b.onnx", &b);
        fb.url = Some(format!("http://127.0.0.1:{}/b.onnx", server.port));
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a), fb]);
        std::fs::write(engine.pack.dir.join("a.onnx"), &a).unwrap();
        std::fs::write(engine.pack.dir.join(OLD_DINO), b"1.1.0").unwrap();
        engine.init_model_pack();
        engine.download_model_pack().unwrap();
        if let Some(h) = engine.pack.worker.lock().take() {
            let _ = h.join();
        }
        assert_eq!(std::fs::read(engine.pack.dir.join("b.onnx")).unwrap(), b);
        assert!(matches!(engine.model_pack().state, ModelPackState::Failed { .. }));
        assert!(engine.pack.dir.join(OLD_DINO).is_file(), "kept until the new pack is ready");
    }

    #[test]
    fn the_older_pack_goes_once_the_new_one_is_ready() {
        let (_tmp, engine, _) = older_pack(20_000);
        let dir = engine.pack.dir.clone();
        std::fs::write(dir.join("b.onnx"), data(20_000, 2)).unwrap();
        std::fs::write(dir.join(format!("{OLD_DINO}.part")), b"x").unwrap();
        engine.kv_set(READY_KEY, &serde_json::to_string(&engine.pack.stamps().unwrap()).unwrap()).unwrap();
        engine.init_model_pack();
        assert_eq!(engine.model_pack().state, ModelPackState::Ready);
        assert!(!dir.join(OLD_DINO).exists() && !dir.join(format!("{OLD_DINO}.part")).exists());
        assert!(dir.join("a.onnx").exists() && dir.join("b.onnx").exists());
    }

    #[test]
    fn failure_details_hold_no_user_name_nor_query() {
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", b"a")]);
        engine.pack_failed_on(
            "download",
            "internal",
            Some("a.onnx"),
            "/Users/camille/Library/x.onnx.part: denied (https://s3.example/a?X-Amz-Signature=z)".into(),
        );
        match engine.model_pack().state {
            ModelPackState::Failed { message, .. } => {
                assert_eq!(message, "~/Library/x.onnx.part: denied (https://s3.example/a?<redacted>)")
            }
            other => panic!("{other:?}"),
        }

        let (a, b) = (data(1000, 1), data(2000, 2));
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a), pack_file("b.onnx", &b)]);
        std::fs::write(engine.pack.dir.join("a.onnx"), &a).unwrap();
        std::fs::write(engine.pack.dir.join("b.onnx"), &b).unwrap();
        let mut failure = check_failure_for(&engine, APP_VERSION);
        failure.message = r"C:\Users\Camille Dupont\AppData\b.onnx: wrong results".into();
        engine.kv_set(FAILED_KEY, &serde_json::to_string(&failure).unwrap()).unwrap();
        engine.init_model_pack();
        match engine.model_pack().state {
            ModelPackState::Failed { code, message, .. } => {
                assert_eq!((code.as_str(), message.as_str()), ("checkFailed", r"~\AppData\b.onnx: wrong results"))
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn cancel_keeps_the_part_and_reports_cancelled() {
        let a = data(400_000, 4);
        let server = serve(vec![("a.onnx", a.clone())], None, None, Duration::from_millis(5));
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a)]);
        *engine.pack.state.lock() =
            ModelPackState::Downloading { received_bytes: 0, total_bytes: 1, bytes_per_second: None };
        let e2 = engine.clone();
        let urls = fixed(&server, "", &["a.onnx"]);
        let worker = std::thread::spawn(move || e2.download_files(&urls));
        let part = engine.pack.dir.join("a.onnx.part");
        let t = Instant::now();
        while stamp(&part).is_none_or(|s| s.size < 50_000) && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let pack = engine.cancel_model_pack();
        assert!(matches!(worker.join().unwrap(), Err(Stop::Cancelled)));
        let kept = stamp(&part).unwrap().size;
        assert!(kept >= 50_000 && kept < a.len() as u64);
        match pack.state {
            ModelPackState::Failed { code, received_bytes, total_bytes, .. } => {
                assert_eq!(code, "cancelled");
                assert!(received_bytes >= 50_000 && total_bytes == a.len() as u64);
            }
            other => panic!("{other:?}"),
        }
        engine.pack.cancel.store(false, Ordering::SeqCst);
        engine.download_files(&fixed(&server, "", &["a.onnx"])).expect("resume");
        assert_eq!(std::fs::read(engine.pack.dir.join("a.onnx")).unwrap(), a);
        assert!(server.ranges.lock().last().unwrap().1 >= 50_000);
    }

    #[test]
    fn the_engine_is_busy_while_a_job_runs() {
        let (_tmp, engine) = engine_with(vec![]);
        assert!(!engine.busy());
        for state in [
            ModelPackState::Downloading { received_bytes: 0, total_bytes: 1, bytes_per_second: None },
            ModelPackState::Preparing { progress: 0.5 },
        ] {
            *engine.pack.state.lock() = state;
            assert!(engine.busy());
        }
        *engine.pack.state.lock() = ModelPackState::Ready;
        assert!(!engine.busy());
        {
            let _export = crate::Counted::new(&engine.exports);
            assert!(engine.busy());
        }
        assert!(!engine.busy());
        engine.running.lock().insert("p".into(), Arc::new(AtomicBool::new(false)));
        assert!(engine.busy());
        engine.running.lock().remove("p");
        assert!(!engine.busy());
    }

    #[test]
    fn a_model_replaced_under_the_same_name_and_size_asks_for_an_update() {
        let (a, old, new) = (data(30_000, 1), data(20_000, 2), data(20_000, 3));
        let server = serve(vec![("b.onnx", new.clone())], None, None, Duration::ZERO);
        let mut fb = pack_file("b.onnx", &new);
        fb.url = Some(format!("http://127.0.0.1:{}/b.onnx", server.port));
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a), fb]);
        let dir = engine.pack.dir.clone();
        std::fs::write(dir.join("a.onnx"), &a).unwrap();
        std::fs::write(dir.join("b.onnx"), &old).unwrap();
        engine.kv_set(READY_KEY, &serde_json::to_string(&engine.pack.stamps().unwrap()).unwrap()).unwrap();
        let sha = crate::sha256_hex_for_tests;
        engine.save_checksums(&[("a.onnx".to_string(), sha(&a)), ("b.onnx".to_string(), sha(&old))].into());
        engine.init_model_pack();
        match engine.model_pack().state {
            ModelPackState::Failed { code, received_bytes, total_bytes, .. } => {
                assert_eq!((code.as_str(), total_bytes - received_bytes), ("updateRequired", 20_000));
            }
            other => panic!("{other:?}"),
        }
        engine.download_files(&fixed(&server, "", &["b.onnx"])).expect("update");
        engine.init_model_pack();
        assert_eq!(std::fs::read(dir.join("b.onnx")).unwrap(), new, "the new file is not taken for the old one");
        assert_eq!(server.ranges.lock().len(), 1, "a.onnx is not downloaded again");
        let worker = engine.pack.worker.lock().take();
        if let Some(h) = worker {
            let _ = h.join();
        }
    }

    #[test]
    fn a_pack_marked_ready_without_every_file_asks_for_an_update() {
        let (a, b) = (data(30_000, 1), data(20_000, 2));
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a)]);
        std::fs::write(engine.pack.dir.join("a.onnx"), &a).unwrap();
        let ready = serde_json::to_string(&engine.pack.stamps().unwrap()).unwrap();
        let (_tmp, engine) = engine_with(vec![pack_file("a.onnx", &a), pack_file("b.onnx", &b)]);
        std::fs::write(engine.pack.dir.join("a.onnx"), &a).unwrap();
        engine.kv_set(READY_KEY, &ready).unwrap();
        engine.init_model_pack();
        assert!(!engine.maximum_ready());
        match engine.model_pack().state {
            ModelPackState::Failed { code, received_bytes, total_bytes, .. } => {
                assert_eq!(code, "updateRequired");
                assert_eq!(total_bytes - received_bytes, 20_000, "only the missing file is left to download");
            }
            other => panic!("{other:?}"),
        }
    }
}
