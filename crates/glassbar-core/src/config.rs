use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarPosition {
    #[default]
    Bottom,
    Top,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedAppConfig {
    pub label: String,
    pub command: String,
    #[serde(default)]
    pub args: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BarConfig {
    pub position: BarPosition,
    pub height: i32,
    pub margin: i32,
    pub corner_radius: f32,
    pub hide_native_taskbar: bool,
    pub use_24h_clock: bool,
    pub show_seconds: bool,
    pub glass_alpha: u8,
    pub accent_hex: String,
    pub pinned_apps: Vec<PinnedAppConfig>,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            position: BarPosition::Bottom,
            height: 46,
            margin: 8,
            corner_radius: 14.0,
            hide_native_taskbar: true,
            use_24h_clock: false,
            show_seconds: false,
            glass_alpha: 190,
            accent_hex: "#4CC2FF".to_string(),
            pinned_apps: vec![
                PinnedAppConfig {
                    label: "Files".into(),
                    command: "explorer.exe".into(),
                    args: String::new(),
                },
                PinnedAppConfig {
                    label: "Term".into(),
                    command: "wt.exe".into(),
                    args: String::new(),
                },
                PinnedAppConfig {
                    label: "Notes".into(),
                    command: "notepad.exe".into(),
                    args: String::new(),
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandConfig {
    pub enabled: bool,
    pub top_margin: i32,
    pub show_volume_hud: bool,
    pub show_media: bool,
}

impl Default for IslandConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            top_margin: 10,
            show_volume_hud: true,
            show_media: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherConfig {
    pub enabled: bool,
    pub city: String,
    pub latitude: f64,
    pub longitude: f64,
    pub fahrenheit: bool,
    pub refresh_minutes: u32,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            city: "New York".into(),
            latitude: 40.7128,
            longitude: -74.0060,
            fahrenheit: false,
            refresh_minutes: 20,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetsConfig {
    pub enabled: bool,
    pub show_clock_widget: bool,
    pub show_weather_widget: bool,
    pub show_system_widget: bool,
    pub right_margin: i32,
    pub top_margin: i32,
    pub weather: WeatherConfig,
}

impl Default for WidgetsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            show_clock_widget: true,
            show_weather_widget: true,
            show_system_widget: true,
            right_margin: 24,
            top_margin: 24,
            weather: WeatherConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub bar: BarConfig,
    pub island: IslandConfig,
    pub widgets: WidgetsConfig,
}

impl AppConfig {
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("GlassBar").join("config.toml")
    }

    pub fn load_or_create(path: &Path) -> Self {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(cfg) = toml::from_str::<Self>(&content) {
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save(path);
        cfg
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| e.to_string())
    }

    /// Parses `#RRGGBB` into normalized `(r, g, b)` floats in `0.0..=1.0`.
    pub fn accent_rgb(&self) -> (f32, f32, f32) {
        parse_hex_rgb(&self.bar.accent_hex).unwrap_or((0.30, 0.76, 1.0))
    }
}

pub fn parse_hex_rgb(hex: &str) -> Option<(f32, f32, f32)> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_roundtrips_toml() {
        let cfg = AppConfig::default();
        let serialized = toml::to_string_pretty(&cfg).expect("serialize");
        let parsed: AppConfig = toml::from_str(&serialized).expect("deserialize");
        assert_eq!(parsed.bar.height, cfg.bar.height);
        assert_eq!(parsed.bar.position, BarPosition::Bottom);
        assert_eq!(parsed.widgets.weather.city, "New York");
        assert!(parsed.island.enabled);
    }

    #[test]
    fn hex_color_parser() {
        let (r, g, b) = parse_hex_rgb("#FF8000").unwrap();
        assert!((r - 1.0).abs() < 0.01);
        assert!((g - 0.502).abs() < 0.01);
        assert!(b.abs() < 0.01);
        assert!(parse_hex_rgb("invalid").is_none());
    }
}
