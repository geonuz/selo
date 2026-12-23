//! App updates, through Tauri's updater plugin.
//!
//! A release publishes `latest.json` next to an installer and a portable ZIP,
//! both signed with the updater key (`plugins.updater` in `tauri.conf.json`).
//! Release builds read it shortly after launch and every six hours; the window
//! offers what they find. Once accepted and no job is under way, the installed
//! app runs the new installer and the portable copy replaces its own files
//! ([`portable`]).
//!
//! `SELO_DISABLE_UPDATER=1` turns all of it off.

pub mod portable;

use crate::AppState;
use serde::Serialize;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, Updater, UpdaterExt};

/// The portable ZIP in `latest.json`; the installer is `windows-x86_64`.
const PORTABLE_TARGET: &str = "windows-x86_64-portable";

/// Leaves launch to the things that matter first.
const FIRST_CHECK: Duration = Duration::from_secs(8);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// A connection that fails now and then (antivirus and ad blockers that read HTTPS) works a moment later.
const TRIES: u32 = 3;
const RETRY_AFTER: Duration = Duration::from_secs(3);
/// How often a downloaded update looks for the end of the jobs under way.
const BUSY_POLL: Duration = Duration::from_secs(1);
/// Progress events, at most this often.
const PROGRESS_EVERY: Duration = Duration::from_millis(120);

/// Where updates stand (`UpdateStatus` in the contract), sent to the window
/// as `update-status` events.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum UpdateStatus {
    /// Not checked yet.
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        /// The CHANGELOG.md section of that version.
        notes: Option<String>,
    },
    Downloading {
        version: String,
        /// From 0 to 1, when the size is known.
        progress: Option<f64>,
    },
    /// Downloaded and verified: installs and restarts as soon as no job is
    /// under way (`waiting` while one is).
    Restarting {
        version: String,
        waiting: bool,
    },
    Failed {
        /// `offline`, `unsupported`, `signature` or `internal`.
        code: &'static str,
        message: String,
        /// The update that failed to install, which can be tried again;
        /// `None` when checking failed.
        version: Option<String>,
    },
    /// A debug build, or `SELO_DISABLE_UPDATER`.
    Disabled,
}

/// Why checking or installing failed, in terms the window can explain.
fn error_code(error: &Error) -> &'static str {
    match error {
        Error::Reqwest(_) | Error::Network(_) | Error::Http(_) | Error::ReleaseNotFound => "offline",
        Error::TargetNotFound(_) | Error::TargetsNotFound(_) | Error::UnsupportedOs | Error::UnsupportedArch => {
            "unsupported"
        }
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => "signature",
        _ => "internal",
    }
}

fn failed(error: &Error, version: Option<String>) -> UpdateStatus {
    UpdateStatus::Failed { code: error_code(error), message: error.to_string(), version }
}

pub struct Updates {
    status: Mutex<UpdateStatus>,
    /// The update found by the last check, ready to install.
    pending: Mutex<Option<Update>>,
    /// `selo.exe` of a portable copy.
    portable: Option<PathBuf>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Updates {
    fn status(&self) -> UpdateStatus {
        lock(&self.status).clone()
    }

    fn set(&self, app: &AppHandle, status: UpdateStatus) {
        *lock(&self.status) = status.clone();
        if let Err(e) = app.emit("update-status", status) {
            log::warn!("event update-status not delivered: {e}");
        }
    }
}

fn disabled_by(value: Option<&str>) -> bool {
    value
        .map(|v| v.trim().to_ascii_lowercase())
        .is_some_and(|v| !v.is_empty() && !matches!(v.as_str(), "0" | "false" | "no" | "off"))
}

/// The share of a download done, when its size is known.
fn progress(downloaded: u64, total: Option<u64>) -> Option<f64> {
    total.filter(|total| *total > 0).map(|total| (downloaded as f64 / total as f64).min(1.0))
}

/// Keeps track of updates and, in release builds, checks for them in the
/// background. `portable`: the program file of a portable copy.
pub fn start(app: &AppHandle, portable: Option<PathBuf>) {
    let switched_off = disabled_by(std::env::var("SELO_DISABLE_UPDATER").ok().as_deref());
    let disabled = cfg!(debug_assertions) || switched_off;
    app.manage(Updates {
        status: Mutex::new(if disabled { UpdateStatus::Disabled } else { UpdateStatus::Idle }),
        pending: Mutex::new(None),
        portable: portable.clone(),
    });
    if let Some(program) = portable {
        thread::spawn(move || portable::clean_up(&program));
    }
    if disabled {
        if switched_off {
            log::info!("Updates are turned off (SELO_DISABLE_UPDATER)");
        }
        return;
    }
    let app = app.clone();
    let spawned = thread::Builder::new().name("updates".into()).spawn(move || {
        thread::sleep(FIRST_CHECK);
        loop {
            tauri::async_runtime::block_on(check(&app, false));
            thread::sleep(CHECK_EVERY);
        }
    });
    if let Err(e) = spawned {
        log::warn!("Could not schedule update checks: {e}");
    }
}

fn updater(app: &AppHandle, portable: bool) -> Result<Updater, Error> {
    let builder = app.updater_builder();
    if portable { builder.target(PORTABLE_TARGET) } else { builder }.build()
}

/// Tries again when the server could not be reached.
async fn persist<T, F: Future<Output = Result<T, Error>>>(wait: Duration, attempt: impl Fn() -> F) -> Result<T, Error> {
    let mut tries = 1;
    loop {
        match attempt().await {
            Err(e) if tries < TRIES && error_code(&e) == "offline" => {
                log::info!("Update check failed ({e}), trying again");
                tries += 1;
                pause(wait).await;
            }
            done => return done,
        }
    }
}

/// Asks whether a newer version is published. A check asked from the
/// window shows its outcome, failures included; a background one only
/// reports news, so an offline computer hears nothing.
async fn check(app: &AppHandle, manual: bool) -> UpdateStatus {
    let updates = app.state::<Updates>();
    let current = updates.status();
    if matches!(current, UpdateStatus::Disabled | UpdateStatus::Downloading { .. } | UpdateStatus::Restarting { .. }) {
        return current;
    }
    if manual {
        updates.set(app, UpdateStatus::Checking);
    }
    let found = match updater(app, updates.portable.is_some()) {
        Ok(updater) => persist(RETRY_AFTER, || updater.check()).await,
        Err(e) => Err(e),
    };
    // The update of an earlier check may have been accepted in the meantime.
    let now = updates.status();
    if matches!(now, UpdateStatus::Downloading { .. } | UpdateStatus::Restarting { .. }) {
        return now;
    }
    let next = match found {
        Ok(Some(update)) => {
            log::info!("selo {} is available", update.version);
            let version = update.version.clone();
            let notes = update.body.clone().filter(|notes| !notes.trim().is_empty());
            *lock(&updates.pending) = Some(update);
            UpdateStatus::Available { version, notes }
        }
        Ok(None) => {
            *lock(&updates.pending) = None;
            UpdateStatus::UpToDate
        }
        Err(e) => {
            log::warn!("Update check failed: {e}");
            if !manual {
                return current;
            }
            failed(&e, None)
        }
    };
    updates.set(app, next.clone());
    next
}

/// A downloaded and verified update.
enum Ready {
    Installer(Vec<u8>),
    Portable(portable::Unpacked),
}

/// Downloads `update`, installs it once no job is under way, and restarts
/// the app. A failure keeps the update, to be tried again.
async fn install(app: &AppHandle, update: Update) {
    let updates = app.state::<Updates>();
    let version = update.version.clone();
    updates.set(app, UpdateStatus::Downloading { version: version.clone(), progress: Some(0.0) });

    let mut downloaded = 0u64;
    let mut last_report = Instant::now();
    let bytes = update
        .download(
            |chunk, total| {
                downloaded += chunk as u64;
                if last_report.elapsed() >= PROGRESS_EVERY {
                    last_report = Instant::now();
                    updates.set(
                        app,
                        UpdateStatus::Downloading { version: version.clone(), progress: progress(downloaded, total) },
                    );
                }
            },
            || {},
        )
        .await;
    let bytes = match bytes {
        Ok(bytes) => bytes,
        Err(e) => return fail(app, &updates, update, &e),
    };

    // Unpacking takes a while and replaces nothing yet: it comes before the wait.
    let ready = match updates.portable.clone() {
        None => Ready::Installer(bytes),
        Some(program) => {
            updates.set(app, UpdateStatus::Restarting { version: version.clone(), waiting: false });
            match blocking(move || portable::unpack(&bytes, &program)).await {
                Ok(unpacked) => Ready::Portable(unpacked),
                Err(e) => return fail(app, &updates, update, &e),
            }
        }
    };

    // Never in the middle of an analysis, an export or the model download.
    let mut waiting = false;
    while busy(app) {
        if !waiting {
            waiting = true;
            log::info!("selo {version} will install once the work under way is done");
            updates.set(app, UpdateStatus::Restarting { version: version.clone(), waiting: true });
        }
        pause(BUSY_POLL).await;
    }
    updates.set(app, UpdateStatus::Restarting { version: version.clone(), waiting: false });
    let installed = match ready {
        Ready::Installer(bytes) => update.install(&bytes),
        Ready::Portable(unpacked) => blocking(move || unpacked.replace()).await,
    };
    if let Err(e) = installed {
        return fail(app, &updates, update, &e);
    }
    log::info!("Installed selo {version}; restarting");
    // Not `app.restart()`: it waits for the event loop, which never ends in a
    // session without a desktop. The installer path ends the app here too.
    app.cleanup_before_exit();
    tauri::process::restart(&app.env());
}

/// Reports a failed install, keeping the update so it can be tried again.
fn fail(app: &AppHandle, updates: &Updates, update: Update, error: &Error) {
    log::warn!("Update to {} failed: {error}", update.version);
    let status = failed(error, Some(update.version.clone()));
    *lock(&updates.pending) = Some(update);
    updates.set(app, status);
}

fn busy(app: &AppHandle) -> bool {
    app.state::<AppState>().engine.busy()
}

/// Runs file work away from the async threads.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> std::io::Result<T> + Send + 'static) -> Result<T, Error> {
    let done = tauri::async_runtime::spawn_blocking(work).await;
    done.unwrap_or_else(|e| Err(std::io::Error::other(e))).map_err(Error::from)
}

async fn pause(duration: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || thread::sleep(duration)).await;
}

// -- commands (`update_status`, `check_for_update`, `install_update`) --------

#[tauri::command]
pub fn update_status(updates: tauri::State<Updates>) -> UpdateStatus {
    updates.status()
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> UpdateStatus {
    check(&app, true).await
}

/// Starts installing the update found by the last check, in the background
/// (progress and failures as `update-status` events). Nothing to do without an
/// update, or while it installs.
#[tauri::command]
pub fn install_update(app: AppHandle) {
    let updates = app.state::<Updates>();
    let Some(update) = lock(&updates.pending).take() else { return };
    tauri::async_runtime::spawn({
        let app = app.clone();
        async move { install(&app, update).await }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_turns_updates_off() {
        for on in ["1", "true", "yes", " TRUE "] {
            assert!(disabled_by(Some(on)), "{on}");
        }
        for off in ["", "0", "false", "No", "off"] {
            assert!(!disabled_by(Some(off)), "{off:?}");
        }
        assert!(!disabled_by(None));
    }

    #[test]
    fn progress_needs_a_known_size() {
        assert_eq!(progress(50, Some(200)), Some(0.25));
        assert_eq!(progress(300, Some(200)), Some(1.0));
        assert_eq!(progress(50, None), None);
        assert_eq!(progress(50, Some(0)), None);
    }

    #[test]
    fn errors_are_sorted_for_the_window() {
        assert_eq!(error_code(&Error::Network("unreachable".into())), "offline");
        assert_eq!(error_code(&Error::ReleaseNotFound), "offline");
        assert_eq!(error_code(&Error::TargetNotFound("windows-aarch64".into())), "unsupported");
        assert_eq!(error_code(&Error::MissingSignedVersion), "signature");
        assert_eq!(error_code(&Error::BinaryNotFoundInArchive), "internal");
    }

    #[test]
    fn an_unreachable_server_is_asked_again() {
        let ask = |fails: u32, error: fn() -> Error| {
            let asked = std::cell::Cell::new(0);
            let done = tauri::async_runtime::block_on(persist(Duration::ZERO, || {
                asked.set(asked.get() + 1);
                let answer = if asked.get() > fails { Ok(()) } else { Err(error()) };
                async move { answer }
            }));
            (done.is_ok(), asked.get())
        };
        assert_eq!(ask(0, || Error::ReleaseNotFound), (true, 1));
        assert_eq!(ask(2, || Error::Network("bad record".into())), (true, 3));
        assert_eq!(ask(9, || Error::Network("bad record".into())), (false, 3));
        assert_eq!(ask(9, || Error::MissingSignedVersion), (false, 1), "asking again changes nothing");
    }

    /// The shape `scripts/package-release.sh` writes.
    const LATEST: &str = r#"{
        "version": "0.2.0",
        "notes": "- Faster",
        "pub_date": "2027-01-07T10:00:00Z",
        "platforms": {
            "windows-x86_64": {"signature": "c2ln", "url": "https://github.com/geonuz/selo/releases/download/v0.2.0/selo-windows-x64-setup.exe"},
            "windows-x86_64-portable": {"signature": "emlw", "url": "https://github.com/geonuz/selo/releases/download/v0.2.0/selo-windows-x64-portable.zip"}
        }
    }"#;

    #[test]
    fn the_release_manifest_reads_as_the_plugin_expects() {
        let release: tauri_plugin_updater::RemoteRelease = serde_json::from_str(LATEST).unwrap();
        assert_eq!(release.version.to_string(), "0.2.0");
        assert_eq!(release.signature("windows-x86_64").unwrap(), "c2ln");
        assert_eq!(release.signature(PORTABLE_TARGET).unwrap(), "emlw");
        assert!(release.download_url("windows-aarch64").is_err());
    }

    #[test]
    fn statuses_read_as_the_contract() {
        let json =
            serde_json::to_value(UpdateStatus::Downloading { version: "1.1.0".into(), progress: Some(0.5) }).unwrap();
        assert_eq!(json, serde_json::json!({ "status": "downloading", "version": "1.1.0", "progress": 0.5 }));
        let json = serde_json::to_value(UpdateStatus::Available { version: "1.1.0".into(), notes: None }).unwrap();
        assert_eq!(json, serde_json::json!({ "status": "available", "version": "1.1.0", "notes": null }));
        let json = serde_json::to_value(UpdateStatus::UpToDate).unwrap();
        assert_eq!(json, serde_json::json!({ "status": "upToDate" }));
        let error = Error::Network("unreachable".into());
        let json = serde_json::to_value(failed(&error, None)).unwrap();
        assert_eq!(json["status"], "failed");
        assert_eq!(json["code"], "offline");
        assert_eq!(json["version"], serde_json::Value::Null);
    }
}
