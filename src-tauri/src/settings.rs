//! App-local settings (never stored in the library folder).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub library_path: Option<PathBuf>,
    pub theme: Theme,
}

const FILE: &str = "settings.json";

/// Missing or unreadable settings fall back to defaults.
pub fn load_settings(config_dir: &Path) -> AppSettings {
    fs::read_to_string(config_dir.join(FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(config_dir: &Path, s: &AppSettings) -> io::Result<()> {
    fs::create_dir_all(config_dir)?;
    let tmp = config_dir.join("settings.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(s)?)?;
    fs::rename(tmp, config_dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_settings_is_default() {
        let d = tempfile::tempdir().unwrap();
        let s = load_settings(d.path());
        assert_eq!(s.library_path, None);
        assert_eq!(s.theme, Theme::System);
    }

    #[test]
    fn corrupt_settings_is_default() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("settings.json"), "{broken").unwrap();
        assert_eq!(load_settings(d.path()), AppSettings::default());
    }

    #[test]
    fn settings_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let cfg = d.path().join("nested/config");
        let s = AppSettings { library_path: Some("D:/Sync/Lodestone".into()), theme: Theme::Dark };
        save_settings(&cfg, &s).unwrap();
        assert_eq!(load_settings(&cfg), s);
        let raw = std::fs::read_to_string(cfg.join("settings.json")).unwrap();
        assert!(raw.contains("\"libraryPath\"") && raw.contains("\"dark\""), "{raw}");
    }
}
