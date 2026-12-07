use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GnomeExtensionState {
    NotInstalled,
    InstalledNeedsRelogin,
    InstalledDisabled,
    Active,
    ActiveNeedsRelogin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinuxBackdropStrategy {
    WaylandExtBackgroundEffect,
    WaylandKWinBlur,
    X11BlurBehind,
    GnomeShellHost,
    StandaloneOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackdropStrategy {
    Native,
    WaylandExtBackgroundEffect,
    WaylandKWinBlur,
    X11BlurBehind,
    GnomeShellHost,
    StandaloneOnly,
}

impl From<LinuxBackdropStrategy> for BackdropStrategy {
    fn from(value: LinuxBackdropStrategy) -> Self {
        match value {
            LinuxBackdropStrategy::WaylandExtBackgroundEffect => {
                Self::WaylandExtBackgroundEffect
            }
            LinuxBackdropStrategy::WaylandKWinBlur => Self::WaylandKWinBlur,
            LinuxBackdropStrategy::X11BlurBehind => Self::X11BlurBehind,
            LinuxBackdropStrategy::GnomeShellHost => Self::GnomeShellHost,
            LinuxBackdropStrategy::StandaloneOnly => Self::StandaloneOnly,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinuxEnvSnapshot {
    pub session_type: Option<String>,
    pub has_wayland_display: bool,
    pub gdk_backend_override: Option<String>,
    pub current_desktop: Option<String>,
    pub has_ext_background_effect: bool,
    pub has_kwin_blur: bool,
    pub has_x11_display: bool,
    pub x11_compositor_name: Option<String>,
}

impl LinuxEnvSnapshot {
    pub fn is_wayland_session(&self) -> bool {
        self.session_type
            .as_deref()
            .map(|s| s.eq_ignore_ascii_case("wayland"))
            .unwrap_or(self.has_wayland_display)
    }

    pub fn forces_x11_backend(&self) -> bool {
        self.gdk_backend_override
            .as_deref()
            .map(|b| b.eq_ignore_ascii_case("x11"))
            .unwrap_or(false)
    }

    pub fn forces_wayland_backend(&self) -> bool {
        self.gdk_backend_override
            .as_deref()
            .map(|b| b.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
    }

    pub fn is_gnome(&self) -> bool {
        self.current_desktop
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .contains("gnome")
    }

    pub fn supports_x11_blur_property(&self) -> bool {
        let cm = self
            .x11_compositor_name
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let desktop = self
            .current_desktop
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();

        cm.contains("kwin")
            || cm.contains("picom")
            || cm.contains("compton")
            || (self.x11_compositor_name.is_some() && desktop.contains("kde"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowsBlurMode {
    Disabled,
    Blur,
    Acrylic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsBlurPlan {
    pub mode: WindowsBlurMode,
    pub rgba: (u8, u8, u8, u8),
}

/// Selects the effective Linux backdrop blur strategy while respecting any explicit
/// `GDK_BACKEND` override:
/// 1. Native Wayland `ext-background-effect-v1` (unless `GDK_BACKEND=x11`)
/// 2. Native Wayland `org_kde_kwin_blur_manager` (unless `GDK_BACKEND=x11`)
/// 3. Native X11 `_KDE_NET_WM_BLUR_BEHIND_REGION` (unless `GDK_BACKEND=wayland`)
/// 4. GNOME 45–50 host (user chooses Standalone vs optional Frosted GNOME extension)
/// 5. Flash-free standalone frosted overlay elsewhere.
pub fn select_linux_strategy(env: &LinuxEnvSnapshot) -> LinuxBackdropStrategy {
    let can_use_wayland = env.is_wayland_session() && !env.forces_x11_backend();
    if can_use_wayland {
        if env.has_ext_background_effect {
            return LinuxBackdropStrategy::WaylandExtBackgroundEffect;
        }
        if env.has_kwin_blur {
            return LinuxBackdropStrategy::WaylandKWinBlur;
        }
    }

    let can_use_x11 = env.has_x11_display && !env.forces_wayland_backend();
    if can_use_x11 && env.supports_x11_blur_property() {
        return LinuxBackdropStrategy::X11BlurBehind;
    }

    if env.is_gnome() {
        return LinuxBackdropStrategy::GnomeShellHost;
    }

    LinuxBackdropStrategy::StandaloneOnly
}

/// Keep native Wayland when `GDK_BACKEND` is explicitly overridden or when the
/// compositor advertises `ext-background-effect-v1` / `org_kde_kwin_blur_manager`.
/// Otherwise prefer XWayland when `DISPLAY` is available so docked floating settings
/// windows and saved `(x, y)` bounds work reliably.
pub fn should_prefer_xwayland(env: &LinuxEnvSnapshot) -> bool {
    env.gdk_backend_override.is_none()
        && env.is_wayland_session()
        && env.has_x11_display
        && !env.has_ext_background_effect
        && !env.has_kwin_blur
}

/// Places the floating settings window beside the main frosted overlay when space permits
/// (preferring the right edge, then left edge), falling back to monitor center while always
/// staying inside the monitor bounds.
pub fn compute_settings_window_position(
    main_rect: WindowRect,
    panel_w: u32,
    panel_h: u32,
    monitor: MonitorRect,
) -> (i32, i32) {
    const GAP: i32 = 14;
    const MARGIN: i32 = 12;

    let mon_right = monitor.x + monitor.width as i32 - MARGIN;
    let mon_left = monitor.x + MARGIN;

    let right_x = main_rect.x + main_rect.width as i32 + GAP;
    let left_x = main_rect.x - GAP - panel_w as i32;

    let preferred_x = if right_x + panel_w as i32 <= mon_right {
        right_x
    } else if left_x >= mon_left {
        left_x
    } else {
        monitor.x + ((monitor.width as i32 - panel_w as i32) / 2)
    };

    let preferred_y = main_rect.y + ((main_rect.height as i32 - panel_h as i32) / 2);
    clamp_rect_in_monitor(preferred_x, preferred_y, panel_w, panel_h, monitor)
}

pub fn clamp_rect_in_monitor(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    monitor: MonitorRect,
) -> (i32, i32) {
    const MARGIN: i32 = 8;
    let min_x = monitor.x + MARGIN;
    let min_y = monitor.y + MARGIN;
    let max_x = (monitor.x + monitor.width as i32 - width as i32 - MARGIN).max(min_x);
    let max_y = (monitor.y + monitor.height as i32 - height as i32 - MARGIN).max(min_y);
    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

pub fn blur_strength_to_macos_radius(strength: u8) -> i32 {
    let clamped = strength.min(100) as f32;
    ((clamped / 100.0) * 64.0).round() as i32
}

pub fn blur_strength_to_gnome_radius(strength: u8) -> u32 {
    let clamped = strength.min(100) as f32;
    ((clamped / 100.0) * 120.0).round() as u32
}

pub fn blur_strength_to_windows_plan(
    strength: u8,
    rgb: (u8, u8, u8),
    opacity: f32,
) -> WindowsBlurPlan {
    let clamped_strength = strength.min(100);
    if clamped_strength == 0 {
        return WindowsBlurPlan {
            mode: WindowsBlurMode::Disabled,
            rgba: (rgb.0, rgb.1, rgb.2, 0),
        };
    }

    let native_alpha = ((opacity.clamp(0.05, 1.0) * 0.25) * 255.0).round() as u8;
    let mode = if clamped_strength <= 35 {
        WindowsBlurMode::Blur
    } else {
        WindowsBlurMode::Acrylic
    };

    WindowsBlurPlan {
        mode,
        rgba: (rgb.0, rgb.1, rgb.2, native_alpha.max(1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnome_50_wayland_without_ext_blur_uses_gnome_shell_host_and_xwayland() {
        let env = LinuxEnvSnapshot {
            session_type: Some("wayland".into()),
            has_wayland_display: true,
            gdk_backend_override: None,
            current_desktop: Some("ubuntu:GNOME".into()),
            has_ext_background_effect: false,
            has_kwin_blur: false,
            has_x11_display: true,
            x11_compositor_name: Some("GNOME Shell".into()),
        };

        assert_eq!(select_linux_strategy(&env), LinuxBackdropStrategy::GnomeShellHost);
        assert!(should_prefer_xwayland(&env));
    }

    #[test]
    fn gnome_51_or_niri_with_ext_background_effect_stays_native_wayland() {
        let env = LinuxEnvSnapshot {
            session_type: Some("wayland".into()),
            has_wayland_display: true,
            gdk_backend_override: None,
            current_desktop: Some("ubuntu:GNOME".into()),
            has_ext_background_effect: true,
            has_kwin_blur: false,
            has_x11_display: true,
            x11_compositor_name: None,
        };

        assert_eq!(
            select_linux_strategy(&env),
            LinuxBackdropStrategy::WaylandExtBackgroundEffect
        );
        assert!(!should_prefer_xwayland(&env));
    }

    #[test]
    fn respects_explicit_gdk_backend_override() {
        let forced_x11 = LinuxEnvSnapshot {
            session_type: Some("wayland".into()),
            has_wayland_display: true,
            gdk_backend_override: Some("x11".into()),
            current_desktop: Some("KDE".into()),
            has_ext_background_effect: true,
            has_kwin_blur: true,
            has_x11_display: true,
            x11_compositor_name: Some("KWin".into()),
        };
        assert_eq!(select_linux_strategy(&forced_x11), LinuxBackdropStrategy::X11BlurBehind);
        assert!(!should_prefer_xwayland(&forced_x11));

        let forced_wayland = LinuxEnvSnapshot {
            session_type: Some("wayland".into()),
            has_wayland_display: true,
            gdk_backend_override: Some("wayland".into()),
            current_desktop: Some("ubuntu:GNOME".into()),
            has_ext_background_effect: false,
            has_kwin_blur: false,
            has_x11_display: true,
            x11_compositor_name: Some("GNOME Shell".into()),
        };
        assert!(!should_prefer_xwayland(&forced_wayland));
        assert_eq!(
            select_linux_strategy(&forced_wayland),
            LinuxBackdropStrategy::GnomeShellHost
        );
    }

    #[test]
    fn kde_wayland_with_kwin_blur_stays_native_wayland() {
        let env = LinuxEnvSnapshot {
            session_type: Some("wayland".into()),
            has_wayland_display: true,
            gdk_backend_override: None,
            current_desktop: Some("KDE".into()),
            has_ext_background_effect: false,
            has_kwin_blur: true,
            has_x11_display: true,
            x11_compositor_name: Some("KWin".into()),
        };

        assert_eq!(select_linux_strategy(&env), LinuxBackdropStrategy::WaylandKWinBlur);
        assert!(!should_prefer_xwayland(&env));
    }

    #[test]
    fn detects_x11_picom_and_kwin_from_compositor_name() {
        let picom_env = LinuxEnvSnapshot {
            session_type: Some("x11".into()),
            has_wayland_display: false,
            gdk_backend_override: None,
            current_desktop: Some("i3".into()),
            has_ext_background_effect: false,
            has_kwin_blur: false,
            has_x11_display: true,
            x11_compositor_name: Some("picom".into()),
        };
        assert_eq!(
            select_linux_strategy(&picom_env),
            LinuxBackdropStrategy::X11BlurBehind
        );
    }

    #[test]
    fn settings_window_docks_beside_main_and_clamps_inside_monitor() {
        let right_monitor = MonitorRect {
            x: 2560,
            y: 0,
            width: 3840,
            height: 2160,
            scale_factor: 1.0,
        };

        let main_near_left = WindowRect {
            x: 2700,
            y: 400,
            width: 600,
            height: 400,
        };
        let (rx, ry) = compute_settings_window_position(main_near_left, 320, 480, right_monitor);
        assert_eq!(rx, 2700 + 600 + 14);
        assert_eq!(ry, 400 - 40);

        let main_near_right = WindowRect {
            x: 5900,
            y: 1900,
            width: 480,
            height: 300,
        };
        let (lx, ly) = compute_settings_window_position(main_near_right, 320, 480, right_monitor);
        assert_eq!(lx, 5900 - 14 - 320);
        assert_eq!(ly, 2160 - 480 - 8);
    }

    #[test]
    fn macos_gnome_and_windows_blur_plans_track_strength() {
        assert_eq!(blur_strength_to_macos_radius(0), 0);
        assert_eq!(blur_strength_to_macos_radius(50), 32);
        assert_eq!(blur_strength_to_macos_radius(100), 64);

        assert_eq!(blur_strength_to_gnome_radius(0), 0);
        assert_eq!(blur_strength_to_gnome_radius(50), 60);
        assert_eq!(blur_strength_to_gnome_radius(100), 120);

        let off = blur_strength_to_windows_plan(0, (255, 255, 255), 0.5);
        assert_eq!(off.mode, WindowsBlurMode::Disabled);

        let soft = blur_strength_to_windows_plan(20, (255, 255, 255), 0.5);
        assert_eq!(soft.mode, WindowsBlurMode::Blur);

        let heavy = blur_strength_to_windows_plan(80, (20, 30, 40), 0.8);
        assert_eq!(heavy.mode, WindowsBlurMode::Acrylic);
        assert_eq!(heavy.rgba.0, 20);
        assert_eq!(heavy.rgba.1, 30);
        assert_eq!(heavy.rgba.2, 40);
        assert!(heavy.rgba.3 > 0);
    }
}
