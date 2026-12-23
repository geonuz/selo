use crate::store::Store;
use crate::{Engine, Result};
use cull_types::{CullSettings, Precision};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    System,
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum AccelerationSetting {
    #[default]
    Auto,
    Cpu,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub theme: Theme,
    pub language: String,
    pub acceleration: AccelerationSetting,
    pub background: bool,
    pub precision: Precision,
    pub cull: CullSettings,
    pub onboarded: bool,
    pub cache_dir: String,
    pub cache_size_bytes: u64,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            theme: Theme::Dark,
            language: String::new(),
            acceleration: AccelerationSetting::Auto,
            background: false,
            precision: Precision::Standard,
            cull: CullSettings::default(),
            onboarded: false,
            cache_dir: String::new(),
            cache_size_bytes: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub theme: Option<Theme>,
    pub language: Option<String>,
    pub acceleration: Option<AccelerationSetting>,
    pub background: Option<bool>,
    pub precision: Option<Precision>,
    pub cull: Option<CullSettings>,
    pub onboarded: Option<bool>,
}

const KEY: &str = "app_settings";
pub const LANGUAGES: &[&str] = &["ko", "en"];

impl AppSettings {
    pub(crate) fn load(store: &Store, cache_dir: &Path) -> AppSettings {
        let mut s: AppSettings =
            store.kv_get(KEY).ok().flatten().and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
        s.cache_dir = cache_dir.to_string_lossy().into_owned();
        s
    }

    pub fn worker_threads(&self) -> usize {
        if self.background {
            crate::system::background_threads()
        } else {
            crate::system::physical_cores().clamp(1, 32)
        }
    }
}

impl Engine {
    pub fn language(&self) -> String {
        let l = self.settings.read().language.clone();
        if LANGUAGES.contains(&l.as_str()) {
            l
        } else {
            "en".into()
        }
    }

    pub fn get_settings(&self) -> AppSettings {
        let mut s = self.settings.read().clone();
        s.cache_size_bytes = self.cache_size();
        s
    }

    pub fn set_settings(&self, patch: SettingsPatch) -> Result<AppSettings> {
        let reload_models;
        {
            let mut s = self.settings.write();
            if let Some(t) = patch.theme {
                s.theme = t;
            }
            if let Some(l) = patch.language.filter(|l| LANGUAGES.contains(&l.as_str())) {
                s.language = l;
            }
            reload_models = patch.acceleration.is_some_and(|a| a != s.acceleration);
            if let Some(a) = patch.acceleration {
                s.acceleration = a;
            }
            if let Some(b) = patch.background {
                s.background = b;
            }
            if let Some(p) = patch.precision {
                s.precision = p;
            }
            if let Some(mut c) = patch.cull {
                c.keep_per_group = c.keep_per_group.clamp(1, 5);
                s.cull = c;
            }
            if let Some(o) = patch.onboarded {
                s.onboarded = o;
            }
            let mut stored = s.clone();
            stored.cache_size_bytes = 0;
            self.store.lock().kv_set(KEY, &serde_json::to_string(&stored)?)?;
        }
        if reload_models {
            self.reload_models();
        }
        Ok(self.get_settings())
    }

    pub fn kv_get(&self, key: &str) -> Result<Option<String>> {
        self.store.lock().kv_get(key)
    }

    pub fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        self.store.lock().kv_set(key, value)
    }

    pub fn kv_delete(&self, key: &str) -> Result<()> {
        self.store.lock().kv_delete(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_workers() {
        let d = AppSettings::default();
        assert!(!d.background && d.precision == Precision::Standard);
        assert_eq!(d.worker_threads(), crate::system::physical_cores().clamp(1, 32));
        let bg = AppSettings { background: true, ..AppSettings::default() };
        assert_eq!(bg.worker_threads(), crate::system::background_threads());
        let json = serde_json::to_value(AppSettings { precision: Precision::Maximum, ..d }).unwrap();
        assert_eq!((json["background"].clone(), json["precision"].clone()), (false.into(), "maximum".into()));
        assert!(json.get("threads").is_none());
        let p: SettingsPatch = serde_json::from_str(r#"{"precision":"maximum","background":true}"#).unwrap();
        assert_eq!((p.precision, p.background), (Some(Precision::Maximum), Some(true)));
        assert!(!d.onboarded, "welcome tour to do");
        let p: SettingsPatch = serde_json::from_str(r#"{"onboarded":true}"#).unwrap();
        assert_eq!(p.onboarded, Some(true));
    }

    #[test]
    fn settings_of_0_1_still_load() {
        let mut old = serde_json::to_value(AppSettings {
            theme: Theme::Light,
            language: "ko".into(),
            background: true,
            precision: Precision::Maximum,
            ..AppSettings::default()
        })
        .unwrap();
        let obj = old.as_object_mut().unwrap();
        obj.remove("onboarded");
        obj.insert("telemetry".into(), true.into());
        obj.insert("noAccount".into(), true.into());
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(&tmp.path().join("library.sqlite")).unwrap();
        store.kv_set(KEY, &old.to_string()).unwrap();
        let s = AppSettings::load(&store, Path::new("/cache"));
        assert_eq!((s.theme, s.language.as_str(), s.background), (Theme::Light, "ko", true));
        assert_eq!(s.precision, Precision::Maximum);
        assert!(!s.onboarded);
        assert_eq!(s.cache_dir, "/cache");
        store.kv_set(KEY, r#"{"theme":"system"}"#).unwrap();
        let s = AppSettings::load(&store, Path::new("/cache"));
        assert_eq!((s.theme, s.precision), (Theme::System, Precision::Standard));
    }
}
