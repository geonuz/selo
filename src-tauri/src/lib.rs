//! selo desktop shell (Tauri).
//!
//! Thin layer over `cull-engine`: every command of `src/lib/contract.ts` is
//! routed to [`cull_engine::commands::dispatch`] by a single invoke handler,
//! engine events are re-emitted as Tauri events, and previews are served by
//! the asset protocol (scope = cache dir + opened project folders).

use cull_engine::commands::{dispatch, error_json, Host};
use cull_engine::{Engine, EngineConfig, EngineError, EventSink, Result as EngineResult};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Commands answered by the engine (`COMMANDS` in `src/lib/contract.ts`).
const COMMANDS: &[&str] = &[
    "app_info",
    "get_settings",
    "set_settings",
    "clear_cache",
    "model_pack",
    "download_model_pack",
    "cancel_model_pack",
    "remove_model_pack",
    "pick_folder",
    "list_projects",
    "open_folder",
    "remove_project",
    "get_project",
    "update_project_meta",
    "start_analysis",
    "cancel_analysis",
    "recompute",
    "set_marks",
    "large_preview",
    "search",
    "stats_overview",
    "export_project",
    "reveal_in_folder",
    "open_external",
];

/// `encodeURIComponent` keeps these characters (Tauri's `convertFileSrc`).
const URI_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

/// Same URL as `convertFileSrc(path)` in the webview.
fn asset_url(path: &Path) -> String {
    let encoded = utf8_percent_encode(&path.to_string_lossy(), URI_COMPONENT).to_string();
    if cfg!(target_os = "windows") {
        format!("http://asset.localhost/{encoded}")
    } else {
        format!("asset://localhost/{encoded}")
    }
}

struct TauriEvents(AppHandle);

impl EventSink for TauriEvents {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        if let Err(e) = self.0.emit(event, payload) {
            log::warn!("event {event} not delivered: {e}");
        }
    }
}

struct TauriHost(AppHandle);

fn host_err(e: impl std::fmt::Display) -> EngineError {
    EngineError::Remote { code: "internal".into(), message: e.to_string() }
}

/// Strips Windows verbatim prefixes (`\\?\UNC\...` and `\\?\C:\...`) that
/// break Windows Shell APIs (`ILCreateFromPathW` / `explorer.exe`) when opening
/// network (SMB/NAS) or canonicalized folders.
fn normalize_windows_shell_path(raw: &str) -> PathBuf {
    let stripped = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\").or_else(|| raw.strip_prefix(r"\\?\unc\")) {
        format!(r"\\{unc}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        let bytes = rest.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            rest.to_string()
        } else {
            raw.to_string()
        }
    } else {
        raw.to_string()
    };
    PathBuf::from(stripped.replace('/', r"\"))
}

impl Host for TauriHost {
    fn pick_folder(&self) -> Option<PathBuf> {
        self.0.dialog().file().blocking_pick_folder().and_then(|p| p.into_path().ok())
    }

    fn reveal(&self, path: &Path) -> EngineResult<()> {
        #[cfg(target_os = "windows")]
        {
            let clean = normalize_windows_shell_path(&path.to_string_lossy());
            let clean_str = clean.to_string_lossy().into_owned();
            if clean.is_dir() {
                if self.0.opener().open_path(&clean_str, None::<&str>).is_ok() {
                    return Ok(());
                }
                std::process::Command::new("explorer.exe")
                    .arg(&clean)
                    .spawn()
                    .map(|_| ())
                    .map_err(host_err)
            } else {
                if self.0.opener().reveal_item_in_dir(&clean).is_ok() {
                    return Ok(());
                }
                std::process::Command::new("explorer.exe")
                    .arg(format!("/select,{clean_str}"))
                    .spawn()
                    .map(|_| ())
                    .map_err(host_err)
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            if path.is_dir() {
                self.0.opener().open_path(path.to_string_lossy().into_owned(), None::<&str>).map_err(host_err)
            } else {
                self.0.opener().reveal_item_in_dir(path).map_err(host_err)
            }
        }
    }

    fn open_external(&self, url: &str) -> EngineResult<()> {
        self.0.opener().open_url(url, None::<&str>).map_err(host_err)
    }

    fn app_version(&self) -> String {
        self.0.package_info().version.to_string()
    }

    fn allow_directory(&self, dir: &Path) {
        if let Err(e) = self.0.asset_protocol_scope().allow_directory(dir, true) {
            log::warn!("asset scope: {e}");
        }
    }
}

/// Models: `SELO_MODELS` (or `PELLI_CULL_MODELS`), else bundled resources, else `../models`
/// next to the sources (dev).
fn models_dir(app: &AppHandle) -> PathBuf {
    if let Ok(dir) = std::env::var("SELO_MODELS").or_else(|_| std::env::var("PELLI_CULL_MODELS")) {
        return PathBuf::from(dir);
    }
    if let Ok(res) = app.path().resource_dir() {
        let bundled = res.join("models");
        if bundled.join("manifest.json").exists() {
            return bundled;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../models")
}

struct AppState {
    engine: Arc<Engine>,
    host: Arc<TauriHost>,
}

/// The log file and the terminal; `RUST_LOG=debug` (a single level) for
/// more on the terminal. Every line is redacted (`cull_engine::redact`: no
/// user name, no credential, no link signature); the file keeps only safe
/// diagnostics ([`FILE_LOG_MODULES`]).
fn log_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri_plugin_log::{RotationStrategy, Target, TargetKind};
    let level = std::env::var("RUST_LOG").ok().and_then(|l| l.parse().ok()).unwrap_or(log::LevelFilter::Info);
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .targets([
            Target::new(TargetKind::Stdout).format(redacted_line),
            Target::new(TargetKind::LogDir { file_name: Some("selo".into()) })
                .filter(file_log_allowed)
                .format(redacted_line),
        ])
        .level(level)
        .max_file_size(LOG_FILE_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(3))
        .build()
}

/// Modules whose records the log file keeps: the Maximum pack, the AI
/// models, the app's start (version, system) and its updates. Not the rest
/// of the engine, whose records name photos and folders (often a client's
/// name), nor the telemetry payloads, nor other crates (HTTP clients, the
/// webview).
const FILE_LOG_MODULES: &[&str] =
    &["cull_engine::modelpack", "cull_ml", "pelli_cull_app_lib::diagnostics"];

/// What the log file keeps: [`FILE_LOG_MODULES`], Info and above.
fn file_log_allowed(meta: &log::Metadata) -> bool {
    let target = meta.target();
    meta.level() <= log::Level::Info
        && FILE_LOG_MODULES.iter().any(|m| target == *m || target.strip_prefix(m).is_some_and(|r| r.starts_with("::")))
}

/// `2026-11-26 14:05:09 [WARN] cull_engine::modelpack: <redacted message>`.
fn redacted_line(out: tauri_plugin_log::fern::FormatCallback, message: &std::fmt::Arguments, record: &log::Record) {
    let t = tauri_plugin_log::TimezoneStrategy::UseLocal.get_now();
    out.finish(format_args!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} [{}] {}: {}",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        record.level(),
        record.target(),
        cull_engine::redact::redact(&message.to_string())
    ))
}

const LOG_FILE_BYTES: u128 = 5 * 1024 * 1024;

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    log::info!(
        target: "pelli_cull_app_lib::diagnostics",
        "selo {} on {} {}",
        env!("CARGO_PKG_VERSION"),
        cull_engine::system::os(),
        cull_engine::system::arch()
    );
    let data_dir = handle.path().app_data_dir()?;
    let cache_dir = handle.path().app_cache_dir()?.join("previews");
    std::fs::create_dir_all(&cache_dir)?;
    handle.asset_protocol_scope().allow_directory(&cache_dir, true)?;
    let engine = Engine::open_deferred(EngineConfig {
        data_dir,
        cache_dir,
        models_dir: models_dir(&handle),
        pack_dir: None,
        url_mapper: Arc::new(|p: &Path| asset_url(p)),
        events: Arc::new(TauriEvents(handle.clone())),
    })?;
    app.manage(AppState { engine, host: Arc::new(TauriHost(handle.clone())) });
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(log_plugin())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(setup)
        .invoke_handler(|invoke| {
            let command = invoke.message.command().to_string();
            if !COMMANDS.contains(&command.as_str()) {
                return false;
            }
            let app = invoke.message.webview().app_handle().clone();
            let args = match invoke.message.payload() {
                tauri::ipc::InvokeBody::Json(v) => v.clone(),
                tauri::ipc::InvokeBody::Raw(_) => serde_json::Value::Null,
            };
            let resolver = invoke.resolver;
            tauri::async_runtime::spawn_blocking(move || {
                let state = app.state::<AppState>();
                match dispatch(&state.engine, state.host.as_ref(), &command, &args) {
                    Ok(v) => resolver.resolve(v),
                    Err(e) => {
                        log::warn!("{command}: {e}");
                        resolver.reject(error_json(&e))
                    }
                }
            });
            true
        })
        .run(tauri::generate_context!())
        .expect("error while running selo");
}

#[cfg(test)]
mod tests {
    use super::{file_log_allowed, normalize_windows_shell_path};
    use log::{Level, MetadataBuilder};
    use std::path::PathBuf;

    #[test]
    fn normalizes_windows_verbatim_unc_and_drive_paths() {
        assert_eq!(
            normalize_windows_shell_path(r"\\?\UNC\nas\photo\행사\돌잔치"),
            PathBuf::from(r"\\nas\photo\행사\돌잔치")
        );
        assert_eq!(
            normalize_windows_shell_path(r"\\?\C:\Users\test\photos"),
            PathBuf::from(r"C:\Users\test\photos")
        );
        assert_eq!(
            normalize_windows_shell_path(r"\\nas\photo\행사"),
            PathBuf::from(r"\\nas\photo\행사")
        );
        assert_eq!(
            normalize_windows_shell_path(r"\\?\Volume{1234}\photos"),
            PathBuf::from(r"\\?\Volume{1234}\photos")
        );
    }

    #[test]
    fn the_log_file_keeps_only_safe_diagnostics() {
        let allowed =
            |target: &str, level: Level| file_log_allowed(&MetadataBuilder::new().target(target).level(level).build());
        assert!(allowed("cull_engine::modelpack", Level::Warn));
        assert!(allowed("cull_ml::maximum", Level::Info));
        assert!(allowed("cull_ml", Level::Info));
        assert!(allowed("pelli_cull_app_lib::diagnostics", Level::Info));
        assert!(!allowed("cull_engine::modelpack", Level::Debug), "Info and above");
        assert!(!allowed("cull_engine::telemetry", Level::Info), "telemetry payloads");
        assert!(!allowed("cull_engine::pipeline", Level::Warn), "photo names");
        assert!(!allowed("cull_engine::upload", Level::Warn));
        assert!(!allowed("pelli_cull_app_lib", Level::Warn), "command errors name folders");
        assert!(!allowed("cull_mlx", Level::Warn));
        assert!(!allowed("ureq::unversioned", Level::Info), "HTTP clients");
        assert!(!allowed("tao::platform_impl", Level::Warn));
    }
}
