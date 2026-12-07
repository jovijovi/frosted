pub mod gnome_ext;
pub mod linux;
pub mod macos;
pub mod policy;
pub mod wayland;
pub mod windows;

use crate::backdrop::policy::{BackdropStrategy, GnomeExtensionState};
use crate::config::AppSettings;
use serde::Serialize;
use tauri::WebviewWindow;

#[derive(Debug, Clone, Serialize)]
pub struct BackdropInfo {
    pub has_native_compositor_blur: bool,
    pub supports_gnome_extension: bool,
    pub gnome_extension_state: GnomeExtensionState,
    pub strategy: BackdropStrategy,
}

#[derive(Debug, Clone)]
pub struct PlatformBackdropContext {
    pub info: BackdropInfo,
    #[cfg(target_os = "linux")]
    pub linux_strategy: policy::LinuxBackdropStrategy,
}

impl PlatformBackdropContext {
    #[cfg(target_os = "linux")]
    pub fn from_linux_probe(probe: linux::LinuxProbeResult) -> Self {
        use policy::LinuxBackdropStrategy;
        let has_native = matches!(
            probe.strategy,
            LinuxBackdropStrategy::WaylandExtBackgroundEffect
                | LinuxBackdropStrategy::WaylandKWinBlur
                | LinuxBackdropStrategy::X11BlurBehind
        );

        Self {
            info: BackdropInfo {
                has_native_compositor_blur: has_native,
                supports_gnome_extension: probe.strategy == LinuxBackdropStrategy::GnomeShellHost,
                gnome_extension_state: probe.gnome_extension_state,
                strategy: BackdropStrategy::from(probe.strategy),
            },
            linux_strategy: probe.strategy,
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn native_default() -> Self {
        Self {
            info: BackdropInfo {
                has_native_compositor_blur: true,
                supports_gnome_extension: false,
                gnome_extension_state: GnomeExtensionState::NotInstalled,
                strategy: BackdropStrategy::Native,
            },
        }
    }
}

pub fn on_window_hidden(window: &WebviewWindow) {
    #[cfg(target_os = "linux")]
    linux::on_window_hidden(window);
    #[cfg(not(target_os = "linux"))]
    let _ = window;
}

pub fn apply_backdrop(
    window: &WebviewWindow,
    settings: &AppSettings,
    ctx: &PlatformBackdropContext,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let _ = ctx;
        macos::apply(window, settings)
    }

    #[cfg(target_os = "windows")]
    {
        let _ = ctx;
        windows::apply(window, settings)
    }

    #[cfg(target_os = "linux")]
    {
        linux::apply(window, settings, ctx.linux_strategy)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = (window, settings, ctx);
        Ok(())
    }
}
