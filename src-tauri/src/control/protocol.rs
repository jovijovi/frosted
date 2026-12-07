use crate::backdrop::policy::{MonitorRect, WindowRect};
use crate::backdrop::BackdropInfo;
use crate::config::{
    normalize_hex, AppSettings, FrostTexture, Language, ResolvedLanguage, SettingsPatch,
    MAX_OPACITY, MIN_OPACITY, MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH,
};
use crate::tray::PALETTE_TRAY_PRESETS;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisibilityAction {
    Show,
    Hide,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenAnchor {
    Center,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    Full,
}

impl ScreenAnchor {
    pub const ALL: [Self; 10] = [
        Self::Center,
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::LeftHalf,
        Self::RightHalf,
        Self::TopHalf,
        Self::BottomHalf,
        Self::Full,
    ];

    pub const fn id_str(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::TopLeft => "top_left",
            Self::TopRight => "top_right",
            Self::BottomLeft => "bottom_left",
            Self::BottomRight => "bottom_right",
            Self::LeftHalf => "left_half",
            Self::RightHalf => "right_half",
            Self::TopHalf => "top_half",
            Self::BottomHalf => "bottom_half",
            Self::Full => "full",
        }
    }

    /// Parses both `snake_case` (`right_half`) and `kebab-case` (`right-half`) values.
    pub fn from_str_flexible(input: &str) -> Option<Self> {
        let normalized = input.trim().to_ascii_lowercase().replace('-', "_");
        Self::ALL
            .into_iter()
            .find(|anchor| anchor.id_str() == normalized)
    }
}

pub fn parse_language_str(raw: &str) -> Result<Language, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "auto" => Ok(Language::Auto),
        "zh" | "zh-cn" | "zh_cn" => Ok(Language::Zh),
        "en" | "en-us" | "en_us" => Ok(Language::En),
        _ => Err(format!("invalid language '{raw}': expected auto|zh|en")),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MonitorSelector {
    Index(usize),
    Name(String),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoundsRequest {
    /// Target physical screen X coordinate (matching `monitors[].x`).
    pub x: Option<i32>,
    /// Target physical screen Y coordinate (matching `monitors[].y`).
    pub y: Option<i32>,
    /// Target logical width in density-independent pixels (clamped to >= 128).
    pub width: Option<u32>,
    /// Target logical height in density-independent pixels (clamped to >= 128).
    pub height: Option<u32>,
    /// Fraction of the target monitor's width in `(0.0, 1.0]` (overrides anchor default, overridden by `width`).
    pub width_ratio: Option<f32>,
    /// Fraction of the target monitor's height in `(0.0, 1.0]` (overrides anchor default, overridden by `height`).
    pub height_ratio: Option<f32>,
    /// Optional monitor selector (0-based index, `"primary"`, or name/substring).
    pub monitor: Option<MonitorSelector>,
    /// Optional semantic placement within the target monitor.
    pub align: Option<ScreenAnchor>,
}

impl BoundsRequest {
    pub fn is_empty(&self) -> bool {
        self.x.is_none()
            && self.y.is_none()
            && self.width.is_none()
            && self.height.is_none()
            && self.width_ratio.is_none()
            && self.height_ratio.is_none()
            && self.monitor.is_none()
            && self.align.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ControlRequest {
    GetState,
    SetVisibility { action: VisibilityAction },
    SetAppearance { patch: SettingsPatch },
    SetBounds { bounds: BoundsRequest },
    ResetAppearance,
    Quit,
}

impl ControlRequest {
    /// Write actions that naturally start Frosted when the GUI is not yet running.
    pub fn supports_default_auto_launch(&self) -> bool {
        matches!(
            self,
            Self::SetVisibility {
                action: VisibilityAction::Show | VisibilityAction::Toggle
            } | Self::SetAppearance { .. }
                | Self::SetBounds { .. }
                | Self::ResetAppearance
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteDescriptor {
    pub id: String,
    pub hex: String,
    pub name_en: String,
    pub name_zh: String,
}

pub fn preset_palette_descriptors() -> Vec<PaletteDescriptor> {
    PALETTE_TRAY_PRESETS
        .iter()
        .map(|p| PaletteDescriptor {
            id: p.id_suffix.to_string(),
            hex: p.hex.to_string(),
            name_en: p.en.to_string(),
            name_zh: p.zh.to_string(),
        })
        .collect()
}

pub fn all_texture_ids() -> Vec<&'static str> {
    FrostTexture::ALL.into_iter().map(FrostTexture::id_str).collect()
}

pub fn all_texture_id_strings() -> Vec<String> {
    all_texture_ids().into_iter().map(str::to_string).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub index: usize,
    pub name: Option<String>,
    /// Physical X coordinate on the virtual desktop.
    pub x: i32,
    /// Physical Y coordinate on the virtual desktop.
    pub y: i32,
    /// Physical width in pixels.
    pub width: u32,
    /// Physical height in pixels.
    pub height: u32,
    /// Logical width in density-independent pixels.
    pub logical_width: u32,
    /// Logical height in density-independent pixels.
    pub logical_height: u32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

impl MonitorInfo {
    pub fn from_rect(
        index: usize,
        name: Option<String>,
        rect: MonitorRect,
        is_primary: bool,
    ) -> Self {
        let safe_scale = if rect.scale_factor.is_finite() && rect.scale_factor > 0.0 {
            rect.scale_factor
        } else {
            1.0
        };
        let logical_width = (f64::from(rect.width) / safe_scale).round().max(1.0) as u32;
        let logical_height = (f64::from(rect.height) / safe_scale).round().max(1.0) as u32;
        Self {
            index,
            name,
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            logical_width,
            logical_height,
            scale_factor: safe_scale,
            is_primary,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowRectDto {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlSnapshot {
    pub running: bool,
    pub visible: bool,
    pub position_supported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_applied: Option<bool>,
    pub window_rect: Option<WindowRectDto>,
    pub settings: AppSettings,
    pub backdrop: BackdropInfo,
    pub effective_language: ResolvedLanguage,
    pub monitors: Vec<MonitorInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_textures: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset_palettes: Option<Vec<PaletteDescriptor>>,
}

impl ControlSnapshot {
    pub fn with_presets(mut self) -> Self {
        self.available_textures = Some(all_texture_id_strings());
        self.preset_palettes = Some(preset_palette_descriptors());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ControlResponse {
    Ok { data: ControlSnapshot },
    Err { code: String, message: String },
}

impl ControlResponse {
    pub fn ok(data: ControlSnapshot) -> Self {
        Self::Ok { data }
    }

    pub fn err(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Err {
            code: code.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedBounds {
    pub x: i32,
    pub y: i32,
    pub logical_width: u32,
    pub logical_height: u32,
    pub physical_width: u32,
    pub physical_height: u32,
    pub monitor_index: usize,
    pub position_requested: bool,
    pub size_requested: bool,
}

pub fn validate_appearance_patch(patch: &SettingsPatch) -> Result<(), String> {
    if let Some(blur) = patch.blur_strength {
        if blur > 100 {
            return Err(format!(
                "blur_strength must be between 0 and 100, got {blur}"
            ));
        }
    }
    if let Some(hex) = &patch.tint_hex {
        if normalize_hex(hex).is_none() {
            return Err(format!(
                "invalid tint_hex '{hex}': expected #RGB or #RRGGBB (e.g. #F8FAFC)"
            ));
        }
    }
    if let Some(opacity) = patch.opacity {
        if !opacity.is_finite() || !(MIN_OPACITY..=MAX_OPACITY).contains(&opacity) {
            return Err(format!(
                "opacity must be between {MIN_OPACITY:.2} and {MAX_OPACITY:.2}, got {opacity}"
            ));
        }
    }
    Ok(())
}

fn validate_ratio(name: &str, value: f32) -> Result<f32, String> {
    if !value.is_finite() || value <= 0.0 || value > 1.0 {
        return Err(format!("{name} must be in (0.0, 1.0], got {value}"));
    }
    Ok(value)
}

fn find_monitor_containing_point(monitors: &[MonitorInfo], x: i32, y: i32) -> Option<&MonitorInfo> {
    monitors.iter().find(|m| {
        x >= m.x
            && x < m.x.saturating_add(m.width as i32)
            && y >= m.y
            && y < m.y.saturating_add(m.height as i32)
    })
}

pub fn select_monitor<'a>(
    selector: Option<&MonitorSelector>,
    probe_point: (i32, i32),
    current: WindowRect,
    monitors: &'a [MonitorInfo],
) -> Result<&'a MonitorInfo, String> {
    if monitors.is_empty() {
        return Err("no monitors available".to_string());
    }

    if let Some(sel) = selector {
        return match sel {
            MonitorSelector::Index(idx) => monitors.get(*idx).ok_or_else(|| {
                format!(
                    "monitor index {idx} out of range (available: 0..{})",
                    monitors.len()
                )
            }),
            MonitorSelector::Name(raw) => {
                let needle = raw.trim().to_ascii_lowercase();
                if needle.is_empty() {
                    return Err("monitor name selector must not be empty".to_string());
                }
                if needle == "primary" {
                    return Ok(monitors
                        .iter()
                        .find(|m| m.is_primary)
                        .unwrap_or(&monitors[0]));
                }
                if let Ok(idx) = needle.parse::<usize>() {
                    return monitors.get(idx).ok_or_else(|| {
                        format!(
                            "monitor index {idx} out of range (available: 0..{})",
                            monitors.len()
                        )
                    });
                }
                if let Some(m) = monitors.iter().find(|m| {
                    m.name
                        .as_deref()
                        .map(|n| n.eq_ignore_ascii_case(&needle))
                        .unwrap_or(false)
                }) {
                    return Ok(m);
                }
                if let Some(m) = monitors.iter().find(|m| {
                    m.name
                        .as_deref()
                        .map(|n| n.to_ascii_lowercase().contains(&needle))
                        .unwrap_or(false)
                }) {
                    return Ok(m);
                }
                let available: Vec<String> = monitors
                    .iter()
                    .map(|m| {
                        format!(
                            "{}:{}",
                            m.index,
                            m.name.as_deref().unwrap_or("<unnamed>")
                        )
                    })
                    .collect();
                Err(format!(
                    "monitor '{raw}' not found (available: {})",
                    available.join(", ")
                ))
            }
        };
    }

    // First prefer the monitor containing the requested target point (supports cross-monitor x/y).
    if let Some(m) = find_monitor_containing_point(monitors, probe_point.0, probe_point.1) {
        return Ok(m);
    }

    // Otherwise fall back to the monitor containing the current window center.
    let cx = current.x.saturating_add((current.width / 2) as i32);
    let cy = current.y.saturating_add((current.height / 2) as i32);
    if let Some(m) = find_monitor_containing_point(monitors, cx, cy) {
        return Ok(m);
    }

    Ok(monitors
        .iter()
        .find(|m| m.is_primary)
        .unwrap_or(&monitors[0]))
}

pub fn resolve_bounds_target(
    req: &BoundsRequest,
    current: WindowRect,
    current_logical_size: (u32, u32),
    monitors: &[MonitorInfo],
) -> Result<ResolvedBounds, String> {
    if req.is_empty() {
        return Err(
            "set_bounds requires at least one of x, y, width, height, width_ratio, height_ratio, monitor, or align"
                .to_string(),
        );
    }

    let width_ratio = match req.width_ratio {
        Some(r) => Some(validate_ratio("width_ratio", r)?),
        None => None,
    };
    let height_ratio = match req.height_ratio {
        Some(r) => Some(validate_ratio("height_ratio", r)?),
        None => None,
    };

    let current_center = (
        current.x.saturating_add((current.width / 2) as i32),
        current.y.saturating_add((current.height / 2) as i32),
    );
    let probe_point = (
        req.x.unwrap_or(current_center.0),
        req.y.unwrap_or(current_center.1),
    );
    let monitor = select_monitor(req.monitor.as_ref(), probe_point, current, monitors)?;
    let scale = monitor.scale_factor;

    let max_logical_w = monitor.logical_width.max(MIN_WINDOW_WIDTH);
    let max_logical_h = monitor.logical_height.max(MIN_WINDOW_HEIGHT);

    let (anchor_w, anchor_h) = match req.align {
        Some(ScreenAnchor::LeftHalf | ScreenAnchor::RightHalf) => (
            Some((monitor.logical_width / 2).max(MIN_WINDOW_WIDTH)),
            Some(max_logical_h),
        ),
        Some(ScreenAnchor::TopHalf | ScreenAnchor::BottomHalf) => (
            Some(max_logical_w),
            Some((monitor.logical_height / 2).max(MIN_WINDOW_HEIGHT)),
        ),
        Some(ScreenAnchor::Full) => (Some(max_logical_w), Some(max_logical_h)),
        _ => (None, None),
    };

    let ratio_w =
        width_ratio.map(|r| (f64::from(monitor.logical_width) * f64::from(r)).round() as u32);
    let ratio_h =
        height_ratio.map(|r| (f64::from(monitor.logical_height) * f64::from(r)).round() as u32);

    let logical_width = req
        .width
        .or(ratio_w)
        .or(anchor_w)
        .unwrap_or(current_logical_size.0)
        .clamp(MIN_WINDOW_WIDTH, max_logical_w);
    let logical_height = req
        .height
        .or(ratio_h)
        .or(anchor_h)
        .unwrap_or(current_logical_size.1)
        .clamp(MIN_WINDOW_HEIGHT, max_logical_h);

    let size_requested = req.width.is_some()
        || req.height.is_some()
        || ratio_w.is_some()
        || ratio_h.is_some()
        || anchor_w.is_some()
        || anchor_h.is_some();

    let physical_width = ((f64::from(logical_width) * scale).round() as u32)
        .max(1)
        .min(monitor.width.max(1));
    let physical_height = ((f64::from(logical_height) * scale).round() as u32)
        .max(1)
        .min(monitor.height.max(1));

    let max_x = monitor
        .x
        .saturating_add(monitor.width.saturating_sub(physical_width) as i32);
    let max_y = monitor
        .y
        .saturating_add(monitor.height.saturating_sub(physical_height) as i32);
    let center_x = monitor
        .x
        .saturating_add((monitor.width.saturating_sub(physical_width) / 2) as i32);
    let center_y = monitor
        .y
        .saturating_add((monitor.height.saturating_sub(physical_height) / 2) as i32);

    let effective_anchor = req.align.or_else(|| {
        if req.monitor.is_some() && req.x.is_none() && req.y.is_none() {
            Some(ScreenAnchor::Center)
        } else {
            None
        }
    });

    let (base_x, base_y) = match effective_anchor {
        Some(ScreenAnchor::Center) => (center_x, center_y),
        Some(
            ScreenAnchor::TopLeft
            | ScreenAnchor::LeftHalf
            | ScreenAnchor::TopHalf
            | ScreenAnchor::Full,
        ) => (monitor.x, monitor.y),
        Some(ScreenAnchor::TopRight | ScreenAnchor::RightHalf) => (max_x, monitor.y),
        Some(ScreenAnchor::BottomLeft | ScreenAnchor::BottomHalf) => (monitor.x, max_y),
        Some(ScreenAnchor::BottomRight) => (max_x, max_y),
        None => (current.x, current.y),
    };

    let target_x = req.x.unwrap_or(base_x).clamp(monitor.x, max_x);
    let target_y = req.y.unwrap_or(base_y).clamp(monitor.y, max_y);
    let position_requested =
        req.x.is_some() || req.y.is_some() || req.align.is_some() || req.monitor.is_some();

    Ok(ResolvedBounds {
        x: target_x,
        y: target_y,
        logical_width,
        logical_height,
        physical_width,
        physical_height,
        monitor_index: monitor.index,
        position_requested,
        size_requested,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backdrop::policy::{BackdropStrategy, GnomeExtensionState};

    fn sample_monitors() -> Vec<MonitorInfo> {
        vec![
            MonitorInfo::from_rect(
                0,
                Some("DP-1".into()),
                MonitorRect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                    scale_factor: 1.0,
                },
                true,
            ),
            MonitorInfo::from_rect(
                1,
                Some("HDMI-A-1".into()),
                MonitorRect {
                    x: 1920,
                    y: 0,
                    width: 3840,
                    height: 2160,
                    scale_factor: 2.0,
                },
                false,
            ),
        ]
    }

    #[test]
    fn resolves_all_ten_screen_anchors_accurately() {
        let monitors = sample_monitors();
        let current = WindowRect {
            x: 100,
            y: 100,
            width: 400,
            height: 300,
        };

        let cases = [
            (ScreenAnchor::Center, (760, 390, 400, 300)),
            (ScreenAnchor::TopLeft, (0, 0, 400, 300)),
            (ScreenAnchor::TopRight, (1520, 0, 400, 300)),
            (ScreenAnchor::BottomLeft, (0, 780, 400, 300)),
            (ScreenAnchor::BottomRight, (1520, 780, 400, 300)),
            (ScreenAnchor::LeftHalf, (0, 0, 960, 1080)),
            (ScreenAnchor::RightHalf, (960, 0, 960, 1080)),
            (ScreenAnchor::TopHalf, (0, 0, 1920, 540)),
            (ScreenAnchor::BottomHalf, (0, 540, 1920, 540)),
            (ScreenAnchor::Full, (0, 0, 1920, 1080)),
        ];

        for (anchor, (exp_x, exp_y, exp_w, exp_h)) in cases {
            let req = BoundsRequest {
                align: Some(anchor),
                ..Default::default()
            };
            let res = resolve_bounds_target(&req, current, (400, 300), &monitors)
                .expect("resolve anchor");
            assert_eq!(
                (res.x, res.y, res.logical_width, res.logical_height),
                (exp_x, exp_y, exp_w, exp_h),
                "mismatch for anchor {anchor:?}"
            );
        }
    }

    #[test]
    fn resolves_right_half_and_ratios_on_hidpi_secondary_monitor() {
        let monitors = sample_monitors();
        let current = WindowRect {
            x: 200,
            y: 200,
            width: 420,
            height: 300,
        };
        let req = BoundsRequest {
            monitor: Some(MonitorSelector::Name("hdmi".into())),
            align: Some(ScreenAnchor::RightHalf),
            ..Default::default()
        };

        let resolved = resolve_bounds_target(&req, current, (420, 300), &monitors)
            .expect("resolve right half");
        assert_eq!(resolved.monitor_index, 1);
        assert_eq!(resolved.logical_width, 960);
        assert_eq!(resolved.logical_height, 1080);
        assert_eq!(resolved.physical_width, 1920);
        assert_eq!(resolved.physical_height, 2160);
        assert_eq!(resolved.x, 3840);
        assert_eq!(resolved.y, 0);

        let ratio_req = BoundsRequest {
            monitor: Some(MonitorSelector::Index(1)),
            width_ratio: Some(0.25),
            height_ratio: Some(0.5),
            align: Some(ScreenAnchor::BottomRight),
            ..Default::default()
        };
        let ratio_res =
            resolve_bounds_target(&ratio_req, current, (420, 300), &monitors).expect("ratio");
        assert_eq!(ratio_res.logical_width, 480);
        assert_eq!(ratio_res.logical_height, 540);
        assert_eq!(ratio_res.physical_width, 960);
        assert_eq!(ratio_res.physical_height, 1080);
        assert_eq!(ratio_res.x, 1920 + 3840 - 960);
        assert_eq!(ratio_res.y, 2160 - 1080);
    }

    #[test]
    fn explicit_coordinates_on_secondary_monitor_select_that_monitor() {
        let monitors = sample_monitors();
        let current = WindowRect {
            x: 100,
            y: 100,
            width: 420,
            height: 300,
        };
        let req = BoundsRequest {
            x: Some(2500),
            y: Some(400),
            ..Default::default()
        };

        let resolved =
            resolve_bounds_target(&req, current, (420, 300), &monitors).expect("cross monitor");
        assert_eq!(resolved.monitor_index, 1);
        assert_eq!(resolved.x, 2500);
        assert_eq!(resolved.y, 400);
    }

    #[test]
    fn enforces_minimum_size_and_clamps_out_of_bounds_coordinates() {
        let monitors = sample_monitors();
        let current = WindowRect {
            x: 100,
            y: 100,
            width: 420,
            height: 300,
        };
        let req = BoundsRequest {
            x: Some(99999),
            y: Some(-500),
            width: Some(50),
            height: Some(320),
            ..Default::default()
        };

        let resolved =
            resolve_bounds_target(&req, current, (420, 300), &monitors).expect("clamp");
        assert_eq!(resolved.monitor_index, 0);
        assert_eq!(resolved.logical_width, 128);
        assert_eq!(resolved.logical_height, 320);
        assert_eq!(resolved.x, 1920 - 128);
        assert_eq!(resolved.y, 0);
    }

    #[test]
    fn rejects_invalid_bounds_ratios_and_unknown_monitor() {
        let monitors = sample_monitors();
        let current = WindowRect {
            x: 0,
            y: 0,
            width: 420,
            height: 300,
        };
        assert!(resolve_bounds_target(&BoundsRequest::default(), current, (420, 300), &monitors)
            .is_err());

        let bad_ratio = BoundsRequest {
            width_ratio: Some(1.5),
            ..Default::default()
        };
        assert!(resolve_bounds_target(&bad_ratio, current, (420, 300), &monitors).is_err());

        let bad_mon = BoundsRequest {
            monitor: Some(MonitorSelector::Name("VGA-99".into())),
            ..Default::default()
        };
        assert!(resolve_bounds_target(&bad_mon, current, (420, 300), &monitors).is_err());
    }

    #[test]
    fn validates_appearance_patch_fields() {
        assert!(validate_appearance_patch(&SettingsPatch {
            blur_strength: Some(80),
            tint_hex: Some("#1e293b".into()),
            opacity: Some(0.55),
            ..Default::default()
        })
        .is_ok());

        assert!(validate_appearance_patch(&SettingsPatch {
            blur_strength: Some(120),
            ..Default::default()
        })
        .is_err());

        assert!(validate_appearance_patch(&SettingsPatch {
            tint_hex: Some("not-hex".into()),
            ..Default::default()
        })
        .is_err());

        assert!(validate_appearance_patch(&SettingsPatch {
            opacity: Some(0.01),
            ..Default::default()
        })
        .is_err());
    }

    #[test]
    fn parses_screen_anchor_in_snake_and_kebab_case() {
        assert_eq!(
            ScreenAnchor::from_str_flexible("right-half"),
            Some(ScreenAnchor::RightHalf)
        );
        assert_eq!(
            ScreenAnchor::from_str_flexible("TOP_LEFT"),
            Some(ScreenAnchor::TopLeft)
        );
        assert_eq!(ScreenAnchor::from_str_flexible("diagonal"), None);
    }

    #[test]
    fn request_and_response_round_trip_json_wire_format() {
        let req = ControlRequest::SetBounds {
            bounds: BoundsRequest {
                monitor: Some(MonitorSelector::Index(1)),
                align: Some(ScreenAnchor::LeftHalf),
                width_ratio: Some(0.5),
                ..Default::default()
            },
        };
        let req_json = serde_json::to_string(&req).expect("serialize req");
        let parsed_req: ControlRequest = serde_json::from_str(&req_json).expect("deserialize req");
        assert_eq!(parsed_req, req);

        let snap = ControlSnapshot {
            running: true,
            visible: true,
            position_supported: false,
            position_applied: Some(false),
            window_rect: Some(WindowRectDto {
                x: 0,
                y: 0,
                width: 420,
                height: 300,
            }),
            settings: AppSettings::default(),
            backdrop: BackdropInfo {
                has_native_compositor_blur: true,
                supports_gnome_extension: false,
                gnome_extension_state: GnomeExtensionState::NotInstalled,
                gnome_extension_update_available: false,
                strategy: BackdropStrategy::WaylandExtBackgroundEffect,
            },
            effective_language: ResolvedLanguage::En,
            monitors: sample_monitors(),
            notes: vec!["native Wayland".into()],
            available_textures: None,
            preset_palettes: None,
        }
        .with_presets();

        let resp_ok = ControlResponse::ok(snap);
        let ok_json = serde_json::to_string(&resp_ok).expect("serialize ok");
        let parsed_ok: ControlResponse = serde_json::from_str(&ok_json).expect("deserialize ok");
        assert_eq!(parsed_ok, resp_ok);

        let resp_err = ControlResponse::err("invalid_bounds", "bad monitor");
        let err_json = serde_json::to_string(&resp_err).expect("serialize err");
        let parsed_err: ControlResponse =
            serde_json::from_str(&err_json).expect("deserialize err");
        assert_eq!(parsed_err, resp_err);
    }
}
