mod updates;

use cull_engine::commands::{dispatch, error_json, Host};
use cull_engine::{Engine, EngineConfig, EngineError, EventSink, Result as EngineResult};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

const COMMANDS: &[&str] = &[
    "app_info",
    "get_settings",
    "set_settings",
    "clear_cache",
    "model_pack",
    "download_model_pack",
    "cancel_model_pack",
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
    "save_backup",
    "pick_backup",
    "restore_backup",
    "reveal_in_folder",
    "open_external",
];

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

fn asset_url(path: &Path) -> String {
    format!("http://asset.localhost/{}", utf8_percent_encode(&path.to_string_lossy(), URI_COMPONENT))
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

/// `explorer.exe` and the shell APIs reject verbatim paths (`\\?\C:\`, `\\?\UNC\`).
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

    fn pick_save_path(&self, name: &str) -> Option<PathBuf> {
        let dialog = self.0.dialog().file().set_file_name(name).add_filter("selo", &["json"]);
        dialog.blocking_save_file().and_then(|p| p.into_path().ok())
    }

    fn pick_file(&self, start_in: Option<&Path>) -> Option<PathBuf> {
        let mut dialog = self.0.dialog().file().add_filter("selo", &["json"]);
        if let Some(dir) = start_in {
            dialog = dialog.set_directory(dir);
        }
        dialog.blocking_pick_file().and_then(|p| p.into_path().ok())
    }

    fn reveal(&self, path: &Path) -> EngineResult<()> {
        let clean = normalize_windows_shell_path(&path.to_string_lossy());
        let clean_str = clean.to_string_lossy().into_owned();
        if clean.is_dir() {
            if self.0.opener().open_path(&clean_str, None::<&str>).is_ok() {
                return Ok(());
            }
            std::process::Command::new("explorer.exe").arg(&clean).spawn().map(|_| ()).map_err(host_err)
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

/// The app downloads its models there at the first launch.
fn models_dir(data_dir: &Path) -> PathBuf {
    match std::env::var_os("SELO_MODELS") {
        Some(dir) => dir.into(),
        None if cfg!(debug_assertions) => Path::new(env!("CARGO_MANIFEST_DIR")).join("../models"),
        None => data_dir.join("models"),
    }
}

/// The portable ZIP ships this file next to `selo.exe`; the installer does not.
const PORTABLE_MARKER: &str = "portable.txt";

fn portable_data_dir(exe_dir: &Path) -> Option<PathBuf> {
    exe_dir.join(PORTABLE_MARKER).is_file().then(|| exe_dir.join("data"))
}

fn ensure_writable(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let probe = dir.join(".write-test");
    std::fs::write(&probe, b"")?;
    std::fs::remove_file(probe)
}

enum Storage {
    Installed,
    Portable(PathBuf),
    PortableReadOnly(PathBuf),
}

impl Storage {
    fn detect() -> Storage {
        let portable = std::env::current_exe().ok().and_then(|exe| portable_data_dir(exe.parent()?));
        match portable {
            None => Storage::Installed,
            Some(dir) if ensure_writable(&dir).is_ok() => Storage::Portable(dir),
            Some(dir) => Storage::PortableReadOnly(dir),
        }
    }
}

/// The language the installer and the interface pick too: the one Windows is displayed in.
fn speaks_korean() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: the function takes no argument and only returns a language identifier.
    is_korean(unsafe { GetUserDefaultUILanguage() })
}

fn is_korean(language_id: u16) -> bool {
    const PRIMARY_LANGUAGE: u16 = 0x3FF;
    const LANG_KOREAN: u16 = 0x12;
    language_id & PRIMARY_LANGUAGE == LANG_KOREAN
}

fn read_only_message(dir: &Path, korean: bool) -> String {
    let text = if korean {
        "이 폴더에는 저장할 수 없습니다. selo 폴더를 문서나 USB처럼 쓸 수 있는 곳으로 옮긴 뒤 다시 실행하세요."
    } else {
        "selo cannot write to this folder. Move the selo folder somewhere writable, such as Documents or a USB drive, and start it again."
    };
    format!("{text}\n\n{}", dir.display())
}

fn library_message(database: &Path, cause: &str, korean: bool) -> String {
    let text = if korean {
        "사진 라이브러리를 열 수 없어 selo를 시작하지 못했습니다. 저장 공간이 남아 있는지, 다른 프로그램이 이 파일을 쓰고 있지 않은지 확인한 뒤 다시 실행하세요."
    } else {
        "selo could not open its photo library, so it cannot start. Check that the disk has free space and that no other program uses this file, then start selo again."
    };
    format!("{text}\n\n{}\n{cause}", database.display())
}

/// Without a window or a console, this dialog is all the user would see.
fn show_fatal(app: &tauri::App, message: String) {
    app.dialog().message(message).title("selo").kind(MessageDialogKind::Error).show(|_| std::process::exit(1));
}

struct AppState {
    engine: Arc<Engine>,
    host: Arc<TauriHost>,
}

fn log_plugin(storage: &Storage) -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri_plugin_log::{RotationStrategy, Target, TargetKind};
    let level = std::env::var("RUST_LOG").ok().and_then(|l| l.parse().ok()).unwrap_or(log::LevelFilter::Info);
    let file_name = Some("selo".into());
    let file = match storage {
        Storage::Installed => Some(TargetKind::LogDir { file_name }),
        Storage::Portable(dir) => Some(TargetKind::Folder { path: dir.join("logs"), file_name }),
        Storage::PortableReadOnly(_) => None,
    };
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::Stdout).format(redacted_line))
        .targets(file.map(|kind| Target::new(kind).filter(file_log_allowed).format(redacted_line)))
        .level(level)
        .max_file_size(LOG_FILE_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(3))
        .build()
}

/// The other modules may name photos or a client's folder: they never reach the log file.
const FILE_LOG_MODULES: &[&str] =
    &["cull_engine::modelpack", "cull_ml", "pelli_cull_app_lib::diagnostics", "pelli_cull_app_lib::updates"];

fn file_log_allowed(meta: &log::Metadata) -> bool {
    let target = meta.target();
    meta.level() <= log::Level::Info
        && FILE_LOG_MODULES.iter().any(|m| target == *m || target.strip_prefix(m).is_some_and(|r| r.starts_with("::")))
}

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

fn setup(app: &mut tauri::App, storage: &Storage) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let (data_dir, cache_dir, webview_dir) = match storage {
        Storage::Installed => (handle.path().app_data_dir()?, handle.path().app_cache_dir()?.join("previews"), None),
        Storage::Portable(dir) => (dir.clone(), dir.join("previews"), Some(dir.join("webview"))),
        Storage::PortableReadOnly(dir) => {
            show_fatal(app, read_only_message(dir, speaks_korean()));
            return Ok(());
        }
    };
    log::info!(
        target: "pelli_cull_app_lib::diagnostics",
        "selo {} on {} {}",
        env!("CARGO_PKG_VERSION"),
        cull_engine::system::PLATFORM,
        cull_engine::system::arch()
    );
    let database = data_dir.join("library.sqlite");
    // A failure is reported below: the engine creates this folder too.
    let _ = std::fs::create_dir_all(&cache_dir);
    handle.asset_protocol_scope().allow_directory(&cache_dir, true)?;
    let opened = Engine::open_deferred(EngineConfig {
        cache_dir,
        models_dir: models_dir(&data_dir),
        data_dir,
        url_mapper: Arc::new(|p: &Path| asset_url(p)),
        events: Arc::new(TauriEvents(handle.clone())),
    });
    let engine = match opened {
        Ok(engine) => engine,
        Err(e) => {
            log::error!(target: "pelli_cull_app_lib::diagnostics", "cannot open the library: {e}");
            show_fatal(app, library_message(&database, &e.to_string(), speaks_korean()));
            return Ok(());
        }
    };
    app.manage(AppState { engine, host: Arc::new(TauriHost(handle.clone())) });
    let portable = matches!(storage, Storage::Portable(_)).then(std::env::current_exe).transpose()?;
    updates::start(&handle, portable);
    let config = app.config().app.windows.first().ok_or("no window in tauri.conf.json")?;
    let mut window = WebviewWindowBuilder::from_config(&handle, config)?;
    if let Some(dir) = webview_dir {
        window = window.data_directory(dir);
    }
    window.build()?;
    Ok(())
}

fn update_command(invoke: tauri::ipc::Invoke) -> bool {
    let handler: fn(tauri::ipc::Invoke) -> bool =
        tauri::generate_handler![updates::update_status, updates::check_for_update, updates::install_update];
    handler(invoke)
}

pub fn run() {
    // Reaching this point is the whole check: Windows accepted the program and found its libraries.
    if std::env::args().nth(1).as_deref() == Some(updates::portable::SELF_CHECK) {
        return;
    }
    let storage = Storage::detect();
    let mut context = tauri::generate_context!();
    if !matches!(storage, Storage::Installed) {
        // The single-instance lock is named after the identifier.
        context.config_mut().identifier.push_str(".portable");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(log_plugin(&storage))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| setup(app, &storage))
        .invoke_handler(|invoke| {
            let command = invoke.message.command().to_string();
            if !COMMANDS.contains(&command.as_str()) {
                return update_command(invoke);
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
        .run(context)
        .expect("error while running selo");
}

#[cfg(test)]
mod tests {
    use super::{
        file_log_allowed, is_korean, library_message, normalize_windows_shell_path, portable_data_dir,
        read_only_message, PORTABLE_MARKER,
    };
    use log::{Level, MetadataBuilder};
    use std::path::{Path, PathBuf};

    #[test]
    fn normalizes_windows_verbatim_unc_and_drive_paths() {
        assert_eq!(
            normalize_windows_shell_path(r"\\?\UNC\nas\photo\행사\돌잔치"),
            PathBuf::from(r"\\nas\photo\행사\돌잔치")
        );
        assert_eq!(normalize_windows_shell_path(r"\\?\C:\Users\test\photos"), PathBuf::from(r"C:\Users\test\photos"));
        assert_eq!(normalize_windows_shell_path(r"\\nas\photo\행사"), PathBuf::from(r"\\nas\photo\행사"));
        assert_eq!(normalize_windows_shell_path(r"\\?\Volume{1234}\photos"), PathBuf::from(r"\\?\Volume{1234}\photos"));
    }

    #[test]
    fn the_marker_file_keeps_the_data_beside_the_app() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(portable_data_dir(dir.path()), None);
        std::fs::write(dir.path().join(PORTABLE_MARKER), "").unwrap();
        assert_eq!(portable_data_dir(dir.path()), Some(dir.path().join("data")));
    }

    #[test]
    fn korean_windows_gets_korean_and_everyone_else_english() {
        let (korean, english_us, japanese) = (0x0412, 0x0409, 0x0411);
        assert!(is_korean(korean) && !is_korean(english_us) && !is_korean(japanese));
        let dir = Path::new("data");
        assert!(read_only_message(dir, true).starts_with("이 폴더"));
        assert!(read_only_message(dir, false).starts_with("selo cannot"));
        for korean in [true, false] {
            let message = library_message(&dir.join("library.sqlite"), "database disk image is malformed", korean);
            assert!(message.contains("library.sqlite") && message.ends_with("malformed"), "{message}");
        }
    }

    #[test]
    fn the_log_file_keeps_only_safe_diagnostics() {
        let allowed =
            |target: &str, level: Level| file_log_allowed(&MetadataBuilder::new().target(target).level(level).build());
        assert!(allowed("cull_engine::modelpack", Level::Warn));
        assert!(allowed("cull_ml::maximum", Level::Info));
        assert!(allowed("cull_ml", Level::Info));
        assert!(allowed("pelli_cull_app_lib::diagnostics", Level::Info));
        assert!(allowed("pelli_cull_app_lib::updates", Level::Warn));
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
