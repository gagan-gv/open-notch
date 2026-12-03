use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub modules: ModulesConfig,
    #[serde(default)]
    pub pomodoro: PomodoroConfig,
    #[serde(default)]
    pub appearance: AppearanceConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    #[serde(default = "default_collapsed_width")]
    pub collapsed_width: i32,
    #[serde(default = "default_collapsed_height")]
    pub collapsed_height: i32,
    #[serde(default = "default_expanded_width")]
    pub expanded_width: i32,
    #[serde(default = "default_expanded_height")]
    pub expanded_height: i32,
    #[serde(default = "default_hover_debounce_ms")]
    pub hover_debounce_ms: u64,
    #[serde(default = "default_true")]
    pub autostart: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            collapsed_width: default_collapsed_width(),
            collapsed_height: default_collapsed_height(),
            expanded_width: default_expanded_width(),
            expanded_height: default_expanded_height(),
            hover_debounce_ms: default_hover_debounce_ms(),
            autostart: true,
        }
    }
}

fn default_collapsed_width() -> i32 {
    180
}
fn default_collapsed_height() -> i32 {
    32
}
fn default_expanded_width() -> i32 {
    775
}
fn default_expanded_height() -> i32 {
    230
}
fn default_hover_debounce_ms() -> u64 {
    300
}
fn default_true() -> bool {
    true
}
fn default_view() -> String {
    "calendar".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModulesConfig {
    #[serde(default = "default_view")]
    pub default_view: String, // "calendar", "pomodoro", "notes"
    #[serde(default = "default_true")]
    pub enable_media: bool,
    #[serde(default = "default_true")]
    pub enable_calendar: bool,
    #[serde(default = "default_true")]
    pub enable_drops: bool,
    #[serde(default = "default_true")]
    pub enable_clipboard: bool,
    #[serde(default = "default_true")]
    pub enable_pomodoro: bool,
    #[serde(default = "default_true")]
    pub enable_notes: bool,
}

impl Default for ModulesConfig {
    fn default() -> Self {
        Self {
            default_view: default_view(),
            enable_media: true,
            enable_calendar: true,
            enable_drops: true,
            enable_clipboard: true,
            enable_pomodoro: true,
            enable_notes: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PomodoroConfig {
    #[serde(default = "default_work_min")]
    pub work_duration_min: u32,
    #[serde(default = "default_break_min")]
    pub break_duration_min: u32,
}

impl Default for PomodoroConfig {
    fn default() -> Self {
        Self {
            work_duration_min: default_work_min(),
            break_duration_min: default_break_min(),
        }
    }
}

fn default_work_min() -> u32 {
    25
}
fn default_break_min() -> u32 {
    5
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppearanceConfig {
    #[serde(default = "default_accent_theme")]
    pub accent_theme: String,
    #[serde(default = "default_shelf_opacity")]
    pub shelf_opacity: u32,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            accent_theme: default_accent_theme(),
            shelf_opacity: default_shelf_opacity(),
        }
    }
}

fn default_accent_theme() -> String {
    "ocean_blue".to_string()
}

fn default_shelf_opacity() -> u32 {
    96
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            modules: ModulesConfig::default(),
            pomodoro: PomodoroConfig::default(),
            appearance: AppearanceConfig::default(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let config_path = Self::get_config_path();

        if let Some(path) = config_path {
            if path.exists() {
                if let Ok(content) = fs::read_to_string(&path) {
                    if let Ok(config) = toml::from_str::<Config>(&content) {
                        return config;
                    }
                }
            } else {
                // Ensure parent directory exists and write default config
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let default_config = Config::default();
                if let Ok(serialized) = toml::to_string_pretty(&default_config) {
                    let _ = fs::write(&path, serialized);
                }
                return default_config;
            }
        }

        Config::default()
    }

    pub fn save(&self) {
        if let Some(path) = Self::get_config_path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(serialized) = toml::to_string_pretty(self) {
                let _ = fs::write(&path, serialized);
            }
        }
    }

    pub fn update_pomodoro_durations(work_min: u32, break_min: u32) {
        let mut config = Self::load();
        config.pomodoro.work_duration_min = work_min;
        config.pomodoro.break_duration_min = break_min;
        config.save();
    }

    pub fn get_config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|mut p| {
            p.push("open-notch");
            p.push("config.toml");
            p
        })
    }
}

pub fn get_autostart_desktop_path() -> Option<PathBuf> {
    dirs::config_dir().map(|mut p| {
        p.push("autostart");
        p.push("open-notch.desktop");
        p
    })
}

pub fn is_autostart_enabled() -> bool {
    if let Some(path) = get_autostart_desktop_path() {
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                if content.contains("X-GNOME-Autostart-enabled=false") {
                    return false;
                }
            }
            return true;
        }
    }
    let cfg = Config::load();
    cfg.general.autostart
}

pub fn set_autostart_enabled(enabled: bool) {
    let mut cfg = Config::load();
    cfg.general.autostart = enabled;
    cfg.save();

    if let Some(path) = get_autostart_desktop_path() {
        if enabled {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let exec_path = std::env::current_exe()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| "open-notch".to_string());

            let content = format!(
                "[Desktop Entry]\n\
                 Name=OpenNotch\n\
                 GenericName=Desktop Dynamic Notch\n\
                 Comment=A sleek, fluid, and dynamic notch overlay for Linux desktops\n\
                 Exec={}\n\
                 Icon=open-notch\n\
                 Terminal=false\n\
                 Type=Application\n\
                 Categories=Utility;GTK;\n\
                 Keywords=notch;dynamic;island;shelf;media;clipboard;pomodoro;dock;overlay;\n\
                 StartupNotify=false\n\
                 StartupWMClass=open-notch\n\
                 X-GNOME-Autostart-enabled=true\n\
                 X-GNOME-Autostart-Delay=2\n\
                 X-KDE-autostart-after=panel\n",
                exec_path
            );
            let _ = fs::write(&path, content);
        } else {
            if path.exists() {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

pub fn ensure_default_autostart() {
    let cfg = Config::load();
    if cfg.general.autostart {
        if let Some(path) = get_autostart_desktop_path() {
            if !path.exists() {
                set_autostart_enabled(true);
            } else if let Ok(content) = fs::read_to_string(&path) {
                let current_exec = std::env::current_exe()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|_| "open-notch".to_string());
                let expected_line = format!("Exec={}", current_exec);
                if !content.lines().any(|line| line.trim() == expected_line) {
                    set_autostart_enabled(true);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legacy_config_deserializes_with_defaults() {
        let legacy_toml = r#"
[general]
collapsed_width = 200
collapsed_height = 32
expanded_width = 775
expanded_height = 230
hover_debounce_ms = 250

[modules]
default_view = "calendar"
enable_media = true
enable_calendar = true
enable_pomodoro = false
enable_notes = true

[pomodoro]
work_duration_min = 30
break_duration_min = 10
"#;
        let cfg: Config = toml::from_str(legacy_toml).expect("legacy config should parse");
        assert_eq!(cfg.general.collapsed_width, 200);
        assert!(cfg.general.autostart);
        assert!(cfg.modules.enable_drops);
        assert!(cfg.modules.enable_clipboard);
        assert!(!cfg.modules.enable_pomodoro);
        assert_eq!(cfg.appearance.accent_theme, "ocean_blue");
        assert_eq!(cfg.appearance.shelf_opacity, 96);
    }

    #[test]
    fn test_default_config_roundtrip() {
        let mut cfg = Config::default();
        cfg.appearance.accent_theme = "cyber_mint".to_string();
        cfg.appearance.shelf_opacity = 85;
        cfg.modules.enable_drops = false;

        let serialized = toml::to_string_pretty(&cfg).unwrap();
        let parsed: Config = toml::from_str(&serialized).unwrap();
        assert_eq!(parsed.appearance.accent_theme, "cyber_mint");
        assert_eq!(parsed.appearance.shelf_opacity, 85);
        assert!(!parsed.modules.enable_drops);
    }
}
