use serde::Serialize;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinuxEnvSnapshot {
    pub session_type: Option<String>,
    pub has_wayland_display: bool,
    pub current_desktop: Option<String>,
    pub has_x11_display: bool,
    pub x11_compositor_name: Option<String>,
}

impl LinuxEnvSnapshot {
    pub fn is_wayland(&self) -> bool {
        self.session_type
            .as_deref()
            .map(|s| s.eq_ignore_ascii_case("wayland"))
            .unwrap_or(self.has_wayland_display)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinuxBackdropStrategy {
    X11BlurBehind,
    CaptureFallback,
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

/// Selects the effective Linux backdrop strategy based on what Frosted actively
/// drives on the compositor:
/// - On X11 (or KDE XWayland) where the compositor honors `_KDE_NET_WM_BLUR_BEHIND_REGION`
///   (KWin, picom, compton), use native compositor blur.
/// - Elsewhere (e.g., Ubuntu GNOME 50 Wayland), use debounced capture fallback + frost grain.
pub fn select_linux_strategy(env: &LinuxEnvSnapshot) -> LinuxBackdropStrategy {
    if env.has_x11_display && env.supports_x11_blur_property() {
        LinuxBackdropStrategy::X11BlurBehind
    } else {
        LinuxBackdropStrategy::CaptureFallback
    }
}

/// On Wayland sessions where XWayland (`DISPLAY`) is available, running GTK via
/// XWayland unlocks global window coordinates, saved window position restoration,
/// cursor-anchored floating settings popovers, `_KDE_NET_WM_BLUR_BEHIND_REGION` on
/// KWin, and pixel-accurate multi-monitor screenshot cropping.
pub fn should_prefer_xwayland(env: &LinuxEnvSnapshot) -> bool {
    env.is_wayland() && env.has_x11_display
}

/// Compute a floating popover position next to `(cursor_x, cursor_y)` that stays
/// completely inside `monitor` even when the main window is shrunk to 128x128 or
/// sits near any screen edge on a multi-monitor setup.
pub fn compute_popover_position(
    cursor_x: i32,
    cursor_y: i32,
    popover_w: u32,
    popover_h: u32,
    monitor: MonitorRect,
) -> (i32, i32) {
    const OFFSET: i32 = 10;
    const MARGIN: i32 = 8;

    let min_x = monitor.x + MARGIN;
    let min_y = monitor.y + MARGIN;
    let max_x = (monitor.x + monitor.width as i32 - popover_w as i32 - MARGIN).max(min_x);
    let max_y = (monitor.y + monitor.height as i32 - popover_h as i32 - MARGIN).max(min_y);

    let preferred_x =
        if cursor_x + OFFSET + popover_w as i32 + MARGIN <= monitor.x + monitor.width as i32 {
            cursor_x + OFFSET
        } else {
            cursor_x - OFFSET - popover_w as i32
        };

    let preferred_y =
        if cursor_y + OFFSET + popover_h as i32 + MARGIN <= monitor.y + monitor.height as i32 {
            cursor_y + OFFSET
        } else {
            cursor_y - OFFSET - popover_h as i32
        };

    (preferred_x.clamp(min_x, max_x), preferred_y.clamp(min_y, max_y))
}

/// Re-clamp an existing floating popover origin `(x, y)` inside `monitor` after its
/// height grows (for example, expanding the inline custom color drawer).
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

/// Map a window rectangle inside the virtual desktop space onto a captured full-desktop
/// image, gracefully clamping partially off-screen windows and scaling across HiDPI layouts.
pub fn compute_crop_rect(
    window: WindowRect,
    virtual_desktop: MonitorRect,
    image_width: u32,
    image_height: u32,
) -> Option<CropRect> {
    if window.width == 0
        || window.height == 0
        || virtual_desktop.width == 0
        || virtual_desktop.height == 0
        || image_width == 0
        || image_height == 0
    {
        return None;
    }

    let scale_x = image_width as f64 / virtual_desktop.width as f64;
    let scale_y = image_height as f64 / virtual_desktop.height as f64;

    let rel_x0 = (window.x - virtual_desktop.x) as f64 * scale_x;
    let rel_y0 = (window.y - virtual_desktop.y) as f64 * scale_y;
    let rel_x1 = (window.x - virtual_desktop.x + window.width as i32) as f64 * scale_x;
    let rel_y1 = (window.y - virtual_desktop.y + window.height as i32) as f64 * scale_y;

    let x0 = rel_x0.round().clamp(0.0, image_width as f64) as u32;
    let y0 = rel_y0.round().clamp(0.0, image_height as f64) as u32;
    let x1 = rel_x1.round().clamp(0.0, image_width as f64) as u32;
    let y1 = rel_y1.round().clamp(0.0, image_height as f64) as u32;

    if x1 <= x0 || y1 <= y0 {
        return None;
    }

    Some(CropRect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    })
}

pub fn blur_strength_to_macos_radius(strength: u8) -> i32 {
    let clamped = strength.min(100) as f32;
    ((clamped / 100.0) * 64.0).round() as i32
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

pub const POST_SHOW_SUPPRESS_MS: u64 = 900;
pub const MIN_AUTO_CAPTURE_COOLDOWN_MS: u64 = 1500;
pub const AUTO_CAPTURE_DEBOUNCE_MS: u64 = 800;
pub const RECT_JITTER_TOLERANCE_PX: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTrigger {
    Auto,
    Manual,
}

#[derive(Debug, Default)]
pub struct CaptureGate {
    in_flight: bool,
    generation: u64,
    last_captured: Option<WindowRect>,
    suppress_until_ms: u64,
    last_finished_ms: Option<u64>,
}

fn rects_nearly_equal(a: WindowRect, b: WindowRect, tolerance: i32) -> bool {
    (a.x - b.x).abs() <= tolerance
        && (a.y - b.y).abs() <= tolerance
        && (a.width as i64 - b.width as i64).abs() <= i64::from(tolerance)
        && (a.height as i64 - b.height as i64).abs() <= i64::from(tolerance)
}

impl CaptureGate {
    pub fn is_in_flight(&self) -> bool {
        self.in_flight
    }

    pub fn is_suppressed(&self, now_ms: u64) -> bool {
        self.in_flight || now_ms < self.suppress_until_ms
    }

    fn in_auto_cooldown(&self, now_ms: u64) -> bool {
        self.last_finished_ms
            .is_some_and(|t| now_ms < t.saturating_add(MIN_AUTO_CAPTURE_COOLDOWN_MS))
    }

    pub fn should_schedule_auto(&self, rect: WindowRect, now_ms: u64) -> bool {
        if self.is_suppressed(now_ms) {
            return false;
        }
        !self
            .last_captured
            .is_some_and(|prev| rects_nearly_equal(prev, rect, RECT_JITTER_TOLERANCE_PX))
    }

    pub fn try_begin(
        &mut self,
        rect: WindowRect,
        trigger: CaptureTrigger,
        now_ms: u64,
    ) -> Option<u64> {
        if self.in_flight {
            return None;
        }
        if trigger == CaptureTrigger::Auto
            && (!self.should_schedule_auto(rect, now_ms) || self.in_auto_cooldown(now_ms))
        {
            return None;
        }
        self.in_flight = true;
        Some(self.generation)
    }

    pub fn is_current(&self, token: u64) -> bool {
        self.generation == token
    }

    pub fn finish(&mut self, token: u64, captured: Option<WindowRect>, now_ms: u64) -> bool {
        self.in_flight = false;
        self.suppress_until_ms = now_ms.saturating_add(POST_SHOW_SUPPRESS_MS);
        self.last_finished_ms = Some(now_ms);
        if self.generation != token {
            return false;
        }
        if let Some(rect) = captured {
            self.last_captured = Some(rect);
        }
        true
    }

    pub fn clear_backdrop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.last_captured = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnome_50_wayland_prefers_xwayland_and_capture_fallback() {
        let env = LinuxEnvSnapshot {
            session_type: Some("wayland".into()),
            has_wayland_display: true,
            current_desktop: Some("ubuntu:GNOME".into()),
            has_x11_display: true,
            x11_compositor_name: Some("GNOME Shell".into()),
        };

        assert_eq!(select_linux_strategy(&env), LinuxBackdropStrategy::CaptureFallback);
        assert!(should_prefer_xwayland(&env));
    }

    #[test]
    fn detects_wayland_from_wayland_display_when_session_type_is_unset() {
        let env = LinuxEnvSnapshot {
            session_type: None,
            has_wayland_display: true,
            current_desktop: Some("ubuntu:GNOME".into()),
            has_x11_display: true,
            x11_compositor_name: None,
        };

        assert!(env.is_wayland());
        assert!(should_prefer_xwayland(&env));
    }

    #[test]
    fn detects_x11_picom_and_kwin_from_compositor_name() {
        let picom_env = LinuxEnvSnapshot {
            session_type: Some("x11".into()),
            has_wayland_display: false,
            current_desktop: Some("i3".into()),
            has_x11_display: true,
            x11_compositor_name: Some("picom".into()),
        };
        assert_eq!(
            select_linux_strategy(&picom_env),
            LinuxBackdropStrategy::X11BlurBehind
        );

        let kwin_env = LinuxEnvSnapshot {
            session_type: Some("wayland".into()),
            has_wayland_display: true,
            current_desktop: Some("KDE".into()),
            has_x11_display: true,
            x11_compositor_name: Some("KWin".into()),
        };
        assert_eq!(
            select_linux_strategy(&kwin_env),
            LinuxBackdropStrategy::X11BlurBehind
        );
    }

    #[test]
    fn popover_flips_and_clamps_inside_secondary_monitor_bounds() {
        let right_monitor = MonitorRect {
            x: 2560,
            y: 0,
            width: 3840,
            height: 2160,
            scale_factor: 1.0,
        };

        let (x, y) = compute_popover_position(6380, 2140, 292, 360, right_monitor);
        assert_eq!(x, 6380 - 10 - 292);
        assert_eq!(y, 2140 - 10 - 360);
        assert!(x >= right_monitor.x + 8);
        assert!(y >= right_monitor.y + 8);
        assert!(x + 292 <= right_monitor.x + right_monitor.width as i32 - 8);
        assert!(y + 360 <= right_monitor.y + right_monitor.height as i32 - 8);

        // Expanding height past the bottom edge re-clamps cleanly upward
        let (rx, ry) = clamp_rect_in_monitor(x, 1900, 292, 480, right_monitor);
        assert_eq!(rx, x);
        assert_eq!(ry, 2160 - 480 - 8);
    }

    #[test]
    fn crop_rect_maps_multi_monitor_and_clamps_partially_offscreen_window() {
        let virtual_desktop = MonitorRect {
            x: 0,
            y: 0,
            width: 6400,
            height: 2160,
            scale_factor: 1.0,
        };
        let window = WindowRect {
            x: 2400,
            y: -40,
            width: 400,
            height: 300,
        };

        let crop = compute_crop_rect(window, virtual_desktop, 3200, 1080).expect("valid crop");
        assert_eq!(crop.x, 1200);
        assert_eq!(crop.y, 0);
        assert_eq!(crop.width, 200);
        assert_eq!(crop.height, 130);
    }

    #[test]
    fn capture_gate_breaks_post_show_configure_notify_loop_and_jitter() {
        let mut gate = CaptureGate::default();
        let initial = WindowRect {
            x: 4019,
            y: 1057,
            width: 924,
            height: 640,
        };

        let token = gate
            .try_begin(initial, CaptureTrigger::Auto, 1000)
            .expect("initial auto capture begins");
        assert!(!gate.should_schedule_auto(initial, 1050));

        // Capture finishes and window is re-shown at t=1500.
        assert!(gate.finish(token, Some(initial), 1500));

        // Late Mutter/XWayland ConfigureNotify arriving 250ms after show() must be suppressed.
        let shifted = WindowRect {
            x: 4035,
            y: 1070,
            width: 924,
            height: 640,
        };
        assert!(!gate.should_schedule_auto(shifted, 1750));
        assert!(gate.try_begin(shifted, CaptureTrigger::Auto, 1750).is_none());

        // Even well after suppression/cooldown, identical or <=4px jittered rect must not re-capture.
        let jittered = WindowRect {
            x: 4021,
            y: 1059,
            width: 924,
            height: 640,
        };
        assert!(!gate.should_schedule_auto(initial, 5000));
        assert!(!gate.should_schedule_auto(jittered, 5000));
        assert!(gate.try_begin(jittered, CaptureTrigger::Auto, 5000).is_none());

        // A genuine move beyond jitter tolerance after cooldown is allowed.
        let moved = WindowRect {
            x: 3600,
            y: 800,
            width: 924,
            height: 640,
        };
        assert!(gate.should_schedule_auto(moved, 5000));
        assert!(gate.try_begin(moved, CaptureTrigger::Auto, 5000).is_some());
    }

    #[test]
    fn capture_gate_enforces_auto_cooldown_while_allowing_manual_refresh() {
        let mut gate = CaptureGate::default();
        let rect_a = WindowRect {
            x: 200,
            y: 200,
            width: 420,
            height: 300,
        };
        let rect_b = WindowRect {
            x: 800,
            y: 500,
            width: 420,
            height: 300,
        };

        let token = gate
            .try_begin(rect_a, CaptureTrigger::Auto, 1000)
            .expect("first capture");
        assert!(gate.finish(token, Some(rect_a), 1500));

        // Auto capture is blocked during cooldown (1500ms after finish -> until 3000ms).
        assert!(gate.try_begin(rect_b, CaptureTrigger::Auto, 2600).is_none());

        // Explicit manual refresh on the same rect is still allowed immediately after finish.
        assert!(gate.try_begin(rect_a, CaptureTrigger::Manual, 2600).is_some());
    }

    #[test]
    fn capture_gate_invalidates_stale_inflight_capture_on_clear() {
        let mut gate = CaptureGate::default();
        let rect = WindowRect {
            x: 100,
            y: 100,
            width: 420,
            height: 300,
        };

        let stale_token = gate
            .try_begin(rect, CaptureTrigger::Manual, 1000)
            .expect("manual capture starts");

        // User switches to FrostOnly while capture is in flight.
        gate.clear_backdrop();
        assert!(!gate.is_current(stale_token));

        // Completing thread sees stale token and must not record last_captured.
        assert!(!gate.finish(stale_token, Some(rect), 1400));
        assert!(gate.should_schedule_auto(rect, 4000));
    }

    #[test]
    fn macos_and_windows_blur_plans_track_strength() {
        assert_eq!(blur_strength_to_macos_radius(0), 0);
        assert_eq!(blur_strength_to_macos_radius(50), 32);
        assert_eq!(blur_strength_to_macos_radius(100), 64);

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
