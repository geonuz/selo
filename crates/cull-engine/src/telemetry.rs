//! Usage statistics: opt-out (`telemetry` setting, on by default),
//! anonymous in the free version, linked to Plus when Plus is active.
//!
//! A few events tell Pelli how the app is used:
//!
//! | Event | When | `props` |
//! | --- | --- | --- |
//! | `onboarding_completed` | the welcome tour is finished (`onboarded` set) | — |
//! | `app_opened` | at start, at most once a calendar day (UTC) | — |
//! | `analysis_completed` | an analysis of the app analysed ≥ 1 photo | `photos`, `raw`, `jpeg` (this run), `seconds`, `precision`, `selected`, `toReview`, `rejected`, `groups` (the project) |
//! | `export_completed` | an export finished | `photos`, `xmp`, `copied`, `moved` (what was asked) |
//! | `plus_activated` | Plus just became active | `via`: `purchase`, `key`, `account` |
//! | `model_pack_failed` | the Maximum pack failed (not a pause), once per failure; always anonymous | `stage` (`download`, `prepare`, `load`), `code` (`checkFailed`, `unsupported`, `checksum`, `notFound`, `offline`, `diskFull`, `internal`…), `model` (its manifest id, or `null`) |
//! | `telemetry_disabled` | telemetry was turned off: the last one | — |
//!
//! Each payload holds a random install id (a UUID kept in the library only
//! while telemetry is on, deleted when it is turned off, a new one when it
//! is turned back on), the app version, the platform, the processor
//! architecture and the app language. Never a path or a file name. With Plus
//! active, each event also says whose Plus it is: the licence (its signed
//! token, `license` in the payload) or the Pelli account (its token, in the
//! `Authorization` header, as every account request); Pelli then names the
//! licence or the account in its own notes. The free version sends neither:
//! its statistics stay anonymous. Events are sent fire-and-forget, each
//! on its own background thread (`POST /api/cull/telemetry`, 5 s timeout, no
//! retry, nothing kept on disk): telemetry never slows down nor fails
//! anything.
//!
//! Nothing is sent until the host starts the engine's services
//! ([`Engine::start_services`]): the CLI and the tests never do. Debug builds
//! send only to a Pelli named by `PELLI_API_URL`, never to production, and
//! log every event instead.

use crate::Engine;
use parking_lot::RwLock;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

/// Every event, in the order of the table above.
pub const EVENTS: &[&str] = &[
    "onboarding_completed",
    "app_opened",
    "analysis_completed",
    "export_completed",
    "plus_activated",
    "model_pack_failed",
    "telemetry_disabled",
];

/// kv keys.
const INSTALL_ID_KEY: &str = "telemetry.install_id";
/// UTC day number of the last `app_opened`.
const APP_OPENED_KEY: &str = "telemetry.app_opened";
const DAY_MS: i64 = 86_400_000;
const TIMEOUT: Duration = Duration::from_secs(5);

/// Delivers telemetry payloads; must return at once. `bearer`: the Pelli
/// account's token, when the account is what gives Plus.
pub trait TelemetrySender: Send + Sync {
    fn send(&self, payload: Value, bearer: Option<String>);
}

/// `POST <Pelli>/api/cull/telemetry`.
struct HttpSender {
    url: String,
}

impl TelemetrySender for HttpSender {
    fn send(&self, payload: Value, bearer: Option<String>) {
        let url = self.url.clone();
        let job = move || {
            let lang = payload["locale"].as_str().unwrap_or("en").to_string();
            let mut req = crate::pelli::agent(TIMEOUT).post(&url).header("Accept-Language", &lang);
            if let Some(token) = bearer {
                req = req.header("Authorization", format!("Bearer {token}"));
            }
            match req.send_json(&payload) {
                Ok(r) if r.status().is_success() => {}
                Ok(r) => log::debug!("telemetry {}: HTTP {}", payload["event"], r.status()),
                Err(e) => log::debug!("telemetry {}: {e}", payload["event"]),
            }
        };
        if let Err(e) = std::thread::Builder::new().name("telemetry".into()).spawn(job) {
            log::debug!("telemetry not sent: {e}");
        }
    }
}

/// A debug build talking to the production Pelli: log only.
struct LogOnly;

impl TelemetrySender for LogOnly {
    fn send(&self, payload: Value, _bearer: Option<String>) {
        log::info!("telemetry (a debug build sends it only to PELLI_API_URL): {}", loggable(payload));
    }
}

/// A payload as a log line: without the licence token (logs reach a file).
fn loggable(mut payload: Value) -> Value {
    if let Some(o) = payload.as_object_mut() {
        if o.remove("license").is_some() {
            o.insert("license".into(), Value::String("<redacted>".into()));
        }
    }
    payload
}

/// Events always sent anonymously, even with Plus: neither the licence nor
/// the account's token.
const ANONYMOUS: &[&str] = &["model_pack_failed"];

/// The engine's sender: none until the host starts the services.
#[derive(Default)]
pub(crate) struct Telemetry {
    sender: RwLock<Option<Arc<dyn TelemetrySender>>>,
}

/// `arm64` or `x64` (the architecture's Rust name otherwise).
pub fn arch() -> &'static str {
    cull_ml::arch()
}

/// What "What is sent?" shows (`telemetry_preview`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryPreview {
    /// `None` while telemetry is off.
    pub install_id: Option<String>,
    pub events: Vec<&'static str>,
    /// An `analysis_completed` payload as it would be sent, pretty-printed.
    pub example: String,
}

impl Engine {
    /// Where telemetry goes instead of Pelli (tests, another host).
    pub fn set_telemetry_sender(&self, sender: Arc<dyn TelemetrySender>) {
        *self.telemetry.sender.write() = Some(sender);
    }

    /// Sends to Pelli from now on (unless another sender is set).
    pub(crate) fn start_telemetry(&self) {
        let mut slot = self.telemetry.sender.write();
        if slot.is_none() {
            let to_production = !crate::pelli::api_url_configured();
            *slot = Some(if cfg!(debug_assertions) && to_production {
                Arc::new(LogOnly)
            } else {
                Arc::new(HttpSender { url: format!("{}/api/cull/telemetry", self.api_url.read()) })
            });
        }
    }

    /// The install id, created when missing and `create` is set.
    fn install_id(&self, create: bool) -> Option<String> {
        if let Some(id) = self.kv_get(INSTALL_ID_KEY).ok().flatten() {
            return Some(id);
        }
        if !create {
            return None;
        }
        let id = crate::plus::random_uuid();
        match self.kv_set(INSTALL_ID_KEY, &id) {
            Ok(()) => Some(id),
            Err(e) => {
                log::warn!("telemetry install id not saved: {e}");
                None
            }
        }
    }

    fn telemetry_payload(&self, install_id: &str, event: &str, props: Value) -> Value {
        json!({
            "installId": install_id,
            "event": event,
            "appVersion": env!("CARGO_PKG_VERSION"),
            "platform": crate::pelli::os(),
            "arch": arch(),
            "locale": self.language(),
            "props": props,
        })
    }

    /// Sends `event` when telemetry is on. `true` when it went out.
    pub(crate) fn track(&self, event: &str, props: Value) -> bool {
        self.settings.read().telemetry && self.send_event(event, props)
    }

    fn send_event(&self, event: &str, props: Value) -> bool {
        let Some(sender) = self.telemetry.sender.read().clone() else { return false };
        let Some(id) = self.install_id(true) else { return false };
        let mut payload = self.telemetry_payload(&id, event, props);
        let (license, bearer) = if ANONYMOUS.contains(&event) { (None, None) } else { self.plus_identity() };
        if let Some(token) = license {
            payload["license"] = Value::String(token);
        }
        sender.send(payload, bearer);
        true
    }

    /// Whose Plus it is, for the statistics: the licence token, or the
    /// account token when the account gives Plus. Neither without Plus.
    fn plus_identity(&self) -> (Option<String>, Option<String>) {
        if let Some(license) = self.valid_license() {
            return (Some(license.token), None);
        }
        if self.account_plus() {
            return (None, self.token());
        }
        (None, None)
    }

    /// `app_opened`, at most once a calendar day, once the welcome tour is
    /// done.
    pub(crate) fn app_opened(&self) {
        if !self.settings.read().onboarded {
            return;
        }
        let today = crate::now_ms().div_euclid(DAY_MS).to_string();
        if self.kv_get(APP_OPENED_KEY).ok().flatten().as_deref() == Some(today.as_str()) {
            return;
        }
        if self.track("app_opened", json!({})) {
            if let Err(e) = self.kv_set(APP_OPENED_KEY, &today) {
                log::warn!("app_opened not recorded: {e}");
            }
        }
    }

    /// Telemetry was just turned on: a new install id.
    pub(crate) fn telemetry_turned_on(&self) {
        self.install_id(true);
    }

    /// Telemetry was just turned off: one last `telemetry_disabled` when it
    /// had been on after the welcome tour (`notify`), nothing when it is
    /// declined during the tour; then the install id is forgotten.
    pub(crate) fn telemetry_turned_off(&self, notify: bool) {
        if notify {
            self.send_event("telemetry_disabled", json!({}));
        }
        if let Err(e) = self.kv_delete(INSTALL_ID_KEY) {
            log::warn!("telemetry install id not deleted: {e}");
        }
    }

    pub fn telemetry_preview(&self) -> TelemetryPreview {
        let install_id = if self.settings.read().telemetry { self.install_id(true) } else { None };
        let example = self.telemetry_payload(
            install_id.as_deref().unwrap_or("00000000-0000-4000-8000-000000000000"),
            "analysis_completed",
            json!({ "photos": 854, "raw": 854, "jpeg": 0, "seconds": 10.2, "precision": "standard",
                    "selected": 512, "toReview": 201, "rejected": 141, "groups": 97 }),
        );
        TelemetryPreview {
            install_id,
            events: EVENTS.to_vec(),
            example: serde_json::to_string_pretty(&example).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::settings::SettingsPatch;
    use crate::testing::{test_engine, TestSender};
    use crate::NullSink;
    use serde_json::json;
    use std::sync::Arc;

    fn engine(dir: &std::path::Path) -> (Arc<crate::Engine>, Arc<TestSender>) {
        let engine = test_engine(dir, Arc::new(NullSink));
        let sender = Arc::new(TestSender::default());
        engine.set_telemetry_sender(sender.clone());
        (engine, sender)
    }

    fn patch(f: impl FnOnce(&mut SettingsPatch)) -> SettingsPatch {
        let mut p = SettingsPatch::default();
        f(&mut p);
        p
    }

    #[test]
    fn nothing_is_sent_without_a_sender() {
        let tmp = tempfile::tempdir().unwrap();
        let engine = test_engine(tmp.path(), Arc::new(NullSink));
        assert!(!engine.track("app_opened", json!({})));
        engine.set_settings(patch(|p| p.onboarded = Some(true))).unwrap();
        assert_eq!(engine.kv_get(super::INSTALL_ID_KEY).unwrap(), None, "no id for nothing");
    }

    #[test]
    fn selo_disables_telemetry_by_default_and_sends_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let (engine, sender) = engine(tmp.path());
        assert!(!engine.get_settings().telemetry);
        assert_eq!(engine.telemetry_preview().install_id, None);
        engine.start_services();
        engine.set_settings(patch(|p| p.onboarded = Some(true))).unwrap();
        engine.app_opened();
        assert!(!engine.track("export_completed", json!({})));
        assert!(sender.events().is_empty());
        assert_eq!(engine.kv_get(super::INSTALL_ID_KEY).unwrap(), None);
    }

    #[test]
    fn a_logged_payload_holds_no_licence() {
        let line =
            super::loggable(json!({ "event": "app_opened", "license": "eyJ2IjoxfQ.sig", "arch": "x64" })).to_string();
        assert!(!line.contains("eyJ2") && line.contains("<redacted>") && line.contains("app_opened"), "{line}");
    }
}
