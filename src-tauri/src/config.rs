use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub const MIN_WINDOW_WIDTH: u32 = 128;
pub const MIN_WINDOW_HEIGHT: u32 = 128;
pub const DEFAULT_WINDOW_WIDTH: u32 = 420;
pub const DEFAULT_WINDOW_HEIGHT: u32 = 300;
pub const DEFAULT_BLUR_STRENGTH: u8 = 65;
pub const DEFAULT_TINT_HEX: &str = "#F8FAFC";
pub const DEFAULT_OPACITY: f32 = 0.52;
pub const MIN_OPACITY: f32 = 0.05;
pub const MAX_OPACITY: f32 = 1.0;

static TMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Auto,
    Zh,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolvedLanguage {
    Zh,
    En,
}

/// User preference on Linux GNOME 45–50 hosts without native Wayland blur:
/// - `Standalone`: zero extensions, flash-free frosted glass overlay.
/// - `GnomeExtension`: drives Frosted's optional built-in GNOME Shell extension via D-Bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LinuxBlurMode {
    #[default]
    Standalone,
    GnomeExtension,
}

/// Built-in frosted glass texture presets rendered on the overlay surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FrostTexture {
    #[default]
    Sandblasted,
    CoarseFrost,
    Reeded,
    PrivacyGrid,
    DiagonalWeave,
    Smooth,
}

impl FrostTexture {
    pub const ALL: [Self; 6] = [
        Self::Sandblasted,
        Self::CoarseFrost,
        Self::Reeded,
        Self::PrivacyGrid,
        Self::DiagonalWeave,
        Self::Smooth,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowBounds {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: DEFAULT_WINDOW_WIDTH,
            height: DEFAULT_WINDOW_HEIGHT,
            fullscreen: false,
        }
    }
}

impl WindowBounds {
    pub fn sanitized(mut self) -> Self {
        self.width = self.width.max(MIN_WINDOW_WIDTH);
        self.height = self.height.max(MIN_WINDOW_HEIGHT);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub blur_strength: u8,
    pub tint_hex: String,
    pub opacity: f32,
    pub texture: FrostTexture,
    pub always_on_top: bool,
    pub language: Language,
    pub linux_blur_mode: LinuxBlurMode,
    pub bounds: WindowBounds,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            blur_strength: DEFAULT_BLUR_STRENGTH,
            tint_hex: DEFAULT_TINT_HEX.to_string(),
            opacity: DEFAULT_OPACITY,
            texture: FrostTexture::default(),
            always_on_top: true,
            language: Language::Auto,
            linux_blur_mode: LinuxBlurMode::Standalone,
            bounds: WindowBounds::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SettingsPatch {
    pub blur_strength: Option<u8>,
    pub tint_hex: Option<String>,
    pub opacity: Option<f32>,
    pub texture: Option<FrostTexture>,
    pub always_on_top: Option<bool>,
    pub language: Option<Language>,
    pub linux_blur_mode: Option<LinuxBlurMode>,
    pub fullscreen: Option<bool>,
}

impl AppSettings {
    pub fn sanitized(mut self) -> Self {
        self.blur_strength = self.blur_strength.min(100);
        self.tint_hex =
            normalize_hex(&self.tint_hex).unwrap_or_else(|| DEFAULT_TINT_HEX.to_string());
        self.opacity = if self.opacity.is_finite() {
            self.opacity.clamp(MIN_OPACITY, MAX_OPACITY)
        } else {
            DEFAULT_OPACITY
        };
        self.bounds = self.bounds.sanitized();
        self
    }

    pub fn apply_patch(&self, patch: SettingsPatch) -> Self {
        let mut next = self.clone();
        if let Some(blur) = patch.blur_strength {
            next.blur_strength = blur;
        }
        if let Some(tint) = patch.tint_hex {
            next.tint_hex = tint;
        }
        if let Some(opacity) = patch.opacity {
            next.opacity = opacity;
        }
        if let Some(texture) = patch.texture {
            next.texture = texture;
        }
        if let Some(on_top) = patch.always_on_top {
            next.always_on_top = on_top;
        }
        if let Some(language) = patch.language {
            next.language = language;
        }
        if let Some(mode) = patch.linux_blur_mode {
            next.linux_blur_mode = mode;
        }
        if let Some(fullscreen) = patch.fullscreen {
            next.bounds.fullscreen = fullscreen;
        }
        next.sanitized()
    }

    pub fn reset_appearance_keeping_bounds(&self) -> Self {
        Self {
            bounds: self.bounds.clone().sanitized(),
            language: self.language,
            linux_blur_mode: self.linux_blur_mode,
            ..Self::default()
        }
    }

    pub fn tint_rgb(&self) -> (u8, u8, u8) {
        parse_hex_rgb(&self.tint_hex).unwrap_or((248, 250, 252))
    }
}

pub fn parse_hex_rgb(input: &str) -> Option<(u8, u8, u8)> {
    let raw = input.trim().trim_start_matches('#');
    match raw.len() {
        3 => {
            let bytes: Vec<u8> = raw
                .chars()
                .map(|c| c.to_digit(16).map(|d| (d * 17) as u8))
                .collect::<Option<Vec<_>>>()?;
            Some((bytes[0], bytes[1], bytes[2]))
        }
        6 => {
            let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
            let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
            let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

pub fn normalize_hex(input: &str) -> Option<String> {
    let (r, g, b) = parse_hex_rgb(input)?;
    Some(format!("#{r:02X}{g:02X}{b:02X}"))
}

pub fn language_from_locale_tag(tag: &str) -> ResolvedLanguage {
    if tag.trim().to_ascii_lowercase().starts_with("zh") {
        ResolvedLanguage::Zh
    } else {
        ResolvedLanguage::En
    }
}

pub fn detect_system_language() -> ResolvedLanguage {
    if let Some(locale) = sys_locale::get_locale() {
        return language_from_locale_tag(&locale);
    }
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(key) {
            if !val.trim().is_empty() && !val.eq_ignore_ascii_case("c") {
                return language_from_locale_tag(&val);
            }
        }
    }
    ResolvedLanguage::En
}

pub fn resolve_language(pref: Language) -> ResolvedLanguage {
    match pref {
        Language::Zh => ResolvedLanguage::Zh,
        Language::En => ResolvedLanguage::En,
        Language::Auto => detect_system_language(),
    }
}

pub struct SettingsStore;

impl SettingsStore {
    pub fn load(path: &Path) -> AppSettings {
        let Ok(raw) = fs::read_to_string(path) else {
            return AppSettings::default();
        };
        serde_json::from_str::<AppSettings>(&raw)
            .map(AppSettings::sanitized)
            .unwrap_or_default()
    }

    pub fn save(path: &Path, settings: &AppSettings) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let clean = settings.clone().sanitized();
        let serialized = serde_json::to_string_pretty(&clean)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;

        let unique = TMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("settings.json");
        let tmp_path =
            path.with_file_name(format!(".{file_name}.{}.{unique}.tmp", std::process::id()));
        fs::write(&tmp_path, serialized)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn default_linux_blur_mode_is_standalone_non_intrusive() {
        assert_eq!(
            AppSettings::default().linux_blur_mode,
            LinuxBlurMode::Standalone
        );
    }

    #[test]
    fn loads_legacy_settings_json_smoothly_without_screenshot_field() {
        let dir = tempdir().expect("create tempdir");
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r##"{
              "blur_strength": 49,
              "tint_hex": "#F8FAFC",
              "opacity": 0.52,
              "always_on_top": true,
              "language": "zh",
              "linux_fallback_mode": "auto_capture",
              "bounds": { "x": 3230, "y": 828, "width": 924, "height": 640, "fullscreen": false }
            }"##,
        )
        .expect("write legacy json");

        let loaded = SettingsStore::load(&path);
        assert_eq!(loaded.blur_strength, 49);
        assert_eq!(loaded.language, Language::Zh);
        assert_eq!(loaded.linux_blur_mode, LinuxBlurMode::Standalone);
        assert_eq!(loaded.texture, FrostTexture::Sandblasted);
        assert_eq!(loaded.bounds.width, 924);
    }

    #[test]
    fn sanitizes_out_of_bounds_values_and_enforces_128_minimum() {
        let dirty = AppSettings {
            blur_strength: 250,
            tint_hex: "not-a-color".to_string(),
            opacity: f32::NAN,
            texture: FrostTexture::Reeded,
            always_on_top: false,
            language: Language::Zh,
            linux_blur_mode: LinuxBlurMode::GnomeExtension,
            bounds: WindowBounds {
                x: Some(-200),
                y: Some(100),
                width: 40,
                height: 99,
                fullscreen: false,
            },
        };

        let clean = dirty.sanitized();
        assert_eq!(clean.blur_strength, 100);
        assert_eq!(clean.tint_hex, "#F8FAFC");
        assert_eq!(clean.opacity, DEFAULT_OPACITY);
        assert_eq!(clean.bounds.width, 128);
        assert_eq!(clean.bounds.height, 128);
        assert_eq!(clean.bounds.x, Some(-200));
    }

    #[test]
    fn normalizes_short_and_lowercase_hex_colors() {
        assert_eq!(normalize_hex(" #0af "), Some("#00AAFF".to_string()));
        assert_eq!(normalize_hex("1e293b"), Some("#1E293B".to_string()));
        assert_eq!(normalize_hex("#12345"), None);
    }

    #[test]
    fn parses_bcp47_and_posix_locale_tags() {
        assert_eq!(language_from_locale_tag("zh-CN"), ResolvedLanguage::Zh);
        assert_eq!(language_from_locale_tag("zh_TW.UTF-8"), ResolvedLanguage::Zh);
        assert_eq!(language_from_locale_tag("en-US"), ResolvedLanguage::En);
    }

    #[test]
    fn patch_updates_only_supplied_fields_and_clamps_opacity() {
        let base = AppSettings::default();
        let updated = base.apply_patch(SettingsPatch {
            blur_strength: Some(88),
            tint_hex: Some("#bae6fd".to_string()),
            opacity: Some(0.01),
            texture: Some(FrostTexture::PrivacyGrid),
            linux_blur_mode: Some(LinuxBlurMode::GnomeExtension),
            fullscreen: Some(true),
            ..Default::default()
        });

        assert_eq!(updated.blur_strength, 88);
        assert_eq!(updated.tint_hex, "#BAE6FD");
        assert!((updated.opacity - MIN_OPACITY).abs() < f32::EPSILON);
        assert_eq!(updated.texture, FrostTexture::PrivacyGrid);
        assert_eq!(updated.linux_blur_mode, LinuxBlurMode::GnomeExtension);
        assert!(updated.bounds.fullscreen);
        assert_eq!(updated.always_on_top, base.always_on_top);
    }

    #[test]
    fn reset_appearance_preserves_window_bounds_language_and_blur_mode() {
        let custom = AppSettings {
            blur_strength: 15,
            tint_hex: "#1E293B".to_string(),
            opacity: 0.9,
            texture: FrostTexture::CoarseFrost,
            language: Language::Zh,
            linux_blur_mode: LinuxBlurMode::GnomeExtension,
            bounds: WindowBounds {
                x: Some(320),
                y: Some(180),
                width: 640,
                height: 480,
                fullscreen: true,
            },
            ..AppSettings::default()
        };

        let reset = custom.reset_appearance_keeping_bounds();
        assert_eq!(reset.blur_strength, DEFAULT_BLUR_STRENGTH);
        assert_eq!(reset.tint_hex, DEFAULT_TINT_HEX);
        assert_eq!(reset.texture, FrostTexture::Sandblasted);
        assert_eq!(reset.language, Language::Zh);
        assert_eq!(reset.linux_blur_mode, LinuxBlurMode::GnomeExtension);
        assert_eq!(reset.bounds.width, 640);
        assert_eq!(reset.bounds.height, 480);
        assert!(reset.bounds.fullscreen);
    }

    #[test]
    fn settings_store_round_trips_and_recovers_from_corrupt_json() {
        let dir = tempdir().expect("create tempdir");
        let path = dir.path().join("nested").join("settings.json");

        assert_eq!(SettingsStore::load(&path), AppSettings::default());

        let custom = AppSettings {
            blur_strength: 42,
            tint_hex: "#ccfbf1".to_string(),
            bounds: WindowBounds {
                width: 500,
                height: 350,
                ..WindowBounds::default()
            },
            ..AppSettings::default()
        };
        SettingsStore::save(&path, &custom).expect("save settings");

        let loaded = SettingsStore::load(&path);
        assert_eq!(loaded.blur_strength, 42);
        assert_eq!(loaded.tint_hex, "#CCFBF1");
        assert_eq!(loaded.bounds.width, 500);

        fs::write(&path, "{ invalid json").expect("corrupt file");
        assert_eq!(SettingsStore::load(&path), AppSettings::default());
    }
}
