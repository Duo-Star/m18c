//! Persistent application settings (`settings.toml`).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use serde::{Deserialize, Serialize};

use crate::{JmError, page_cache, storage};

const SETTINGS_FILE: &str = "settings.toml";
const DEFAULT_SEED: &str = "#6750A4";

static CURRENT: OnceLock<Mutex<Option<Settings>>> = OnceLock::new();

fn current_slot() -> &'static Mutex<Option<Settings>> {
    CURRENT.get_or_init(|| Mutex::new(None))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Root settings document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub ui: UiSettings,
    pub network: NetworkSettings,
    pub download: DownloadSettings,
    pub cache: CacheSettings,
    pub export: ExportSettings,
    pub reader: ReaderSettings,
    pub layout: LayoutSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    /// `system`, `light` or `dark`.
    pub theme_mode: String,
    /// `preset` or `dynamic`.
    pub color_mode: String,
    /// `#RRGGBB`.
    pub seed_color: String,
    /// `system`, `zh` or `en`.
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkSettings {
    /// `system`, `direct` or `custom`.
    pub proxy_mode: String,
    pub proxy_url: String,
    /// `auto` or `custom`.
    pub mirror_mode: String,
    /// Empty means the built-in mirrors.
    pub mirrors: Vec<String>,
    pub timeout_secs: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadSettings {
    /// Empty means `<data_dir>/downloads`.
    pub root: String,
    pub active_chapters: u32,
    pub page_workers: u32,
    pub auto_resume: bool,
    pub retry_attempts: u32,
    pub retry_base_ms: u32,
    pub page_interval_ms: u32,
    /// Android foreground service for background downloads.
    pub background_service: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    /// `ask`, `skip` or `overwrite`.
    pub skip_mode: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CacheSettings {
    /// Zero means unlimited.
    pub page_cache_max_mb: u32,
}

impl Default for CacheSettings {
    fn default() -> Self {
        Self {
            page_cache_max_mb: 512,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReaderSettings {
    /// `auto`, `paged` or `vertical`.
    pub mode: String,
    /// `ltr` or `rtl`. Only affects horizontal paged reading.
    pub direction: String,
    /// `black`, `dark` or `white`.
    pub background: String,
    pub tap_zones: bool,
    pub double_tap_zoom: bool,
    pub keep_screen_on: bool,
    pub auto_next: bool,
    /// Small gaps between pages in vertical reading mode.
    pub page_gap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutSettings {
    /// 0 means automatic (phone 2, desktop 4).
    pub home: u32,
    pub search: u32,
    pub favorites: u32,
    pub weekly: u32,
    pub library: u32,
    pub related: u32,
}

impl Default for LayoutSettings {
    fn default() -> Self {
        Self {
            home: 0,
            search: 0,
            favorites: 0,
            weekly: 0,
            library: 1,
            related: 0,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 2,
            ui: UiSettings::default(),
            network: NetworkSettings::default(),
            download: DownloadSettings::default(),
            cache: CacheSettings::default(),
            export: ExportSettings::default(),
            reader: ReaderSettings::default(),
            layout: LayoutSettings::default(),
        }
    }
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme_mode: "system".to_owned(),
            color_mode: "preset".to_owned(),
            seed_color: DEFAULT_SEED.to_owned(),
            language: "system".to_owned(),
        }
    }
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            proxy_mode: "system".to_owned(),
            proxy_url: String::new(),
            mirror_mode: "auto".to_owned(),
            mirrors: Vec::new(),
            timeout_secs: 15,
        }
    }
}

impl Default for DownloadSettings {
    fn default() -> Self {
        Self {
            root: String::new(),
            active_chapters: 2,
            page_workers: 4,
            auto_resume: true,
            retry_attempts: 2,
            retry_base_ms: 300,
            page_interval_ms: 0,
            background_service: true,
        }
    }
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            skip_mode: "ask".to_owned(),
        }
    }
}

impl Default for ReaderSettings {
    fn default() -> Self {
        Self {
            mode: "auto".to_owned(),
            direction: "ltr".to_owned(),
            background: "black".to_owned(),
            tap_zones: true,
            double_tap_zoom: true,
            keep_screen_on: true,
            auto_next: true,
            page_gap: true,
        }
    }
}

impl Settings {
    /// Clamp values coming from the UI or a hand-edited TOML file.
    pub fn normalize(&mut self) {
        if self.version < 2 && self.cache.page_cache_max_mb == 0 {
            self.cache.page_cache_max_mb = 512;
        }
        self.version = 2;

        self.ui.theme_mode = pick(&self.ui.theme_mode, &["system", "light", "dark"], "system");
        self.ui.color_mode = pick(&self.ui.color_mode, &["preset", "dynamic"], "preset");
        self.ui.language = pick(&self.ui.language, &["system", "zh", "en"], "system");
        self.ui.seed_color = normalize_color(&self.ui.seed_color);

        self.network.proxy_mode = pick(
            &self.network.proxy_mode,
            &["system", "direct", "custom"],
            "system",
        );
        self.network.proxy_url = self.network.proxy_url.trim().to_owned();
        self.network.mirror_mode = pick(&self.network.mirror_mode, &["auto", "custom"], "auto");
        self.network.mirrors = normalize_mirrors(&self.network.mirrors);
        self.network.timeout_secs = self.network.timeout_secs.clamp(5, 60);

        self.download.root = self.download.root.trim().to_owned();
        self.download.active_chapters = self.download.active_chapters.clamp(1, 4);
        self.download.page_workers = self.download.page_workers.clamp(1, 8);
        self.download.retry_attempts = self.download.retry_attempts.clamp(0, 5);
        self.download.retry_base_ms = self.download.retry_base_ms.clamp(100, 5_000);
        self.download.page_interval_ms = self.download.page_interval_ms.clamp(0, 2_000);

        self.cache.page_cache_max_mb = self.cache.page_cache_max_mb.min(102_400);
        self.export.skip_mode = pick(&self.export.skip_mode, &["ask", "skip", "overwrite"], "ask");

        self.reader.mode = pick(&self.reader.mode, &["auto", "paged", "vertical"], "auto");
        self.reader.direction = pick(&self.reader.direction, &["ltr", "rtl"], "ltr");
        self.reader.background = pick(
            &self.reader.background,
            &["black", "dark", "white"],
            "black",
        );

        for value in [
            &mut self.layout.home,
            &mut self.layout.search,
            &mut self.layout.favorites,
            &mut self.layout.weekly,
            &mut self.layout.library,
            &mut self.layout.related,
        ] {
            *value = (*value).min(6);
        }
    }

    /// Configured download root, or the default under the data directory.
    pub fn download_root(&self) -> Result<PathBuf, JmError> {
        if self.download.root.is_empty() {
            return Ok(storage::paths()?.data_dir.join("downloads"));
        }

        let mut path = if let Some(rest) = self.download.root.strip_prefix("~/") {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join(rest)
        } else {
            PathBuf::from(&self.download.root)
        };
        if !path.is_absolute() {
            path = storage::paths()?.data_dir.join(path);
        }
        Ok(path)
    }

    /// HTTP client configuration derived from network settings.
    pub fn client_config(&self) -> crate::jm::JmClientConfig {
        let proxy = match self.network.proxy_mode.as_str() {
            "direct" => crate::jm::ProxyMode::Direct,
            "custom" => crate::jm::ProxyMode::Custom(self.network.proxy_url.clone()),
            _ => crate::jm::ProxyMode::System,
        };
        let mirrors = if self.network.mirror_mode == "custom" {
            self.network.mirrors.clone()
        } else {
            Vec::new()
        };
        crate::jm::JmClientConfig {
            mirrors,
            proxy,
            timeout_secs: u64::from(self.network.timeout_secs),
            session_cookies: Vec::new(),
            session_cookie_headers: Vec::new(),
            session_mirror: None,
        }
    }

    /// Relative path inside the data directory.
    pub fn path() -> Result<PathBuf, JmError> {
        Ok(storage::paths()?.data_dir.join(SETTINGS_FILE))
    }

    /// Load settings from `<data_dir>/settings.toml`.
    pub fn load() -> Result<Self, JmError> {
        {
            let cache = lock(current_slot());
            if let Some(settings) = cache.as_ref() {
                return Ok(settings.clone());
            }
        }

        let settings = Self::load_from(&Self::path()?)?;
        page_cache::set_limit_mb(settings.cache.page_cache_max_mb);
        *lock(current_slot()) = Some(settings.clone());
        Ok(settings)
    }

    /// Save settings to `<data_dir>/settings.toml` and apply cache limits.
    pub fn save(&self) -> Result<(), JmError> {
        let mut settings = self.clone();
        settings.normalize();
        settings.save_to(&Self::path()?)?;
        page_cache::set_limit_mb(settings.cache.page_cache_max_mb);
        page_cache::enforce_limit(settings.cache.page_cache_max_mb)?;
        *lock(current_slot()) = Some(settings);
        Ok(())
    }

    /// Load from an explicit path. Missing or corrupt files fall back to defaults.
    pub fn load_from(path: &Path) -> Result<Self, JmError> {
        if !path.exists() {
            return Ok(Self::default());
        }

        let text = std::fs::read_to_string(path).map_err(io_error)?;
        match toml::from_str::<Self>(&text) {
            Ok(mut settings) => {
                settings.normalize();
                Ok(settings)
            }
            Err(err) => {
                tracing::warn!(path = %path.display(), %err, "settings file is invalid");
                let broken = path.with_extension("broken");
                let _ = std::fs::rename(path, &broken);
                let mut settings = Self::default();
                settings.normalize();
                Ok(settings)
            }
        }
    }

    /// Save to an explicit path.
    pub fn save_to(&self, path: &Path) -> Result<(), JmError> {
        let mut settings = self.clone();
        settings.normalize();
        let text = toml::to_string_pretty(&settings)
            .map_err(|err| JmError::Storage(format!("cannot encode settings: {err}")))?;
        storage::write_atomic(path, text.as_bytes())
    }
}

fn pick(value: &str, allowed: &[&str], fallback: &str) -> String {
    let value = value.trim().to_ascii_lowercase();
    if allowed.contains(&value.as_str()) {
        value
    } else {
        fallback.to_owned()
    }
}

fn normalize_color(value: &str) -> String {
    let value = value.trim();
    let valid = value.len() == 7
        && value.starts_with('#')
        && value[1..].chars().all(|c| c.is_ascii_hexdigit());
    if valid {
        value.to_ascii_uppercase()
    } else {
        DEFAULT_SEED.to_owned()
    }
}

fn normalize_mirrors(values: &[String]) -> Vec<String> {
    let mut output = Vec::new();
    for value in values {
        let value = value.trim().trim_end_matches('/').to_owned();
        if value.is_empty() || output.contains(&value) {
            continue;
        }
        output.push(value);
    }
    output
}

fn io_error(err: std::io::Error) -> JmError {
    JmError::Storage(err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("m18c-settings-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root.join(SETTINGS_FILE)
    }

    #[test]
    fn defaults_match_product_choices() {
        let settings = Settings::default();
        assert_eq!(settings.ui.theme_mode, "system");
        assert_eq!(settings.ui.language, "system");
        assert_eq!(settings.network.timeout_secs, 15);
        assert_eq!(settings.download.active_chapters, 2);
        assert_eq!(settings.download.page_workers, 4);
        assert!(settings.download.auto_resume);
        assert_eq!(settings.download.retry_attempts, 2);
        assert_eq!(settings.download.page_interval_ms, 0);
        assert!(settings.download.background_service);
        assert_eq!(settings.export.skip_mode, "ask");
        assert_eq!(settings.reader.mode, "auto");
        assert_eq!(settings.reader.direction, "ltr");
        assert_eq!(settings.reader.background, "black");
        assert!(settings.reader.tap_zones);
        assert!(settings.reader.double_tap_zoom);
        assert!(settings.reader.keep_screen_on);
        assert!(settings.reader.auto_next);
        assert!(settings.reader.page_gap);
        assert_eq!(settings.cache.page_cache_max_mb, 512);
        assert_eq!(settings.layout.home, 0);
        assert_eq!(settings.layout.favorites, 0);
        assert_eq!(settings.layout.library, 1);
    }

    #[test]
    fn old_unlimited_cache_migrates_to_512() {
        let mut settings = Settings {
            version: 1,
            cache: CacheSettings {
                page_cache_max_mb: 0,
            },
            ..Settings::default()
        };
        settings.normalize();
        assert_eq!(settings.version, 2);
        assert_eq!(settings.cache.page_cache_max_mb, 512);
    }

    #[test]
    fn normalize_clamps_unsafe_values() {
        let mut settings = Settings::default();
        settings.ui.theme_mode = "neon".to_owned();
        settings.ui.color_mode = "weird".to_owned();
        settings.ui.seed_color = "purple".to_owned();
        settings.network.proxy_mode = "unknown".to_owned();
        settings.network.timeout_secs = 999;
        settings.download.active_chapters = 99;
        settings.download.page_workers = 0;
        settings.download.retry_attempts = 99;
        settings.download.retry_base_ms = 1;
        settings.download.page_interval_ms = 9999;
        settings.export.skip_mode = "never".to_owned();
        settings.reader.mode = "diagonal".to_owned();
        settings.reader.direction = "ttb".to_owned();
        settings.reader.background = "purple".to_owned();
        settings.layout.home = 99;
        settings.normalize();

        assert_eq!(settings.ui.theme_mode, "system");
        assert_eq!(settings.ui.color_mode, "preset");
        assert_eq!(settings.ui.seed_color, DEFAULT_SEED);
        assert_eq!(settings.network.proxy_mode, "system");
        assert_eq!(settings.network.timeout_secs, 60);
        assert_eq!(settings.download.active_chapters, 4);
        assert_eq!(settings.download.page_workers, 1);
        assert_eq!(settings.download.retry_attempts, 5);
        assert_eq!(settings.download.retry_base_ms, 100);
        assert_eq!(settings.download.page_interval_ms, 2000);
        assert_eq!(settings.export.skip_mode, "ask");
        assert_eq!(settings.reader.mode, "auto");
        assert_eq!(settings.reader.direction, "ltr");
        assert_eq!(settings.reader.background, "black");
        assert_eq!(settings.layout.home, 6);
    }

    #[test]
    fn toml_round_trip_keeps_values() {
        let path = temp_path("roundtrip");
        let mut settings = Settings::default();
        settings.ui.theme_mode = "dark".to_owned();
        settings.ui.seed_color = "#112233".to_owned();
        settings.network.mirror_mode = "custom".to_owned();
        settings.network.mirrors = vec!["example.com".to_owned()];
        settings.download.active_chapters = 3;
        settings.reader.mode = "vertical".to_owned();
        settings.reader.direction = "rtl".to_owned();
        settings.reader.background = "dark".to_owned();
        settings.reader.tap_zones = false;
        settings.layout.favorites = 3;
        settings.save_to(&path).unwrap();

        let loaded = Settings::load_from(&path).unwrap();
        assert_eq!(loaded, settings);
    }

    #[test]
    fn client_config_maps_network_settings() {
        let mut settings = Settings::default();
        settings.network.proxy_mode = "custom".to_owned();
        settings.network.proxy_url = "http://127.0.0.1:7890".to_owned();
        settings.network.mirror_mode = "custom".to_owned();
        settings.network.mirrors = vec!["example.com".to_owned()];
        settings.network.timeout_secs = 20;
        settings.normalize();

        let config = settings.client_config();
        assert_eq!(
            config.proxy,
            crate::jm::ProxyMode::Custom("http://127.0.0.1:7890".to_owned())
        );
        assert_eq!(config.mirrors, vec!["example.com".to_owned()]);
        assert_eq!(config.timeout_secs, 20);
    }

    #[test]
    fn corrupt_file_falls_back_and_is_backed_up() {
        let path = temp_path("corrupt");
        std::fs::write(&path, b"not = [valid").unwrap();

        let loaded = Settings::load_from(&path).unwrap();
        assert_eq!(loaded, Settings::default());
        assert!(!path.exists());
        assert!(path.with_extension("broken").exists());
    }
}
