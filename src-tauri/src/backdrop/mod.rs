pub mod linux;
pub mod macos;
pub mod policy;
pub mod windows;

use crate::config::AppSettings;
use serde::Serialize;
use tauri::WebviewWindow;

#[derive(Debug, Clone, Serialize)]
pub struct BackdropInfo {
    pub supports_capture_fallback: bool,
    pub prefers_capture_fallback: bool,
}

#[derive(Debug, Clone)]
pub struct PlatformBackdropContext {
    pub info: BackdropInfo,
    #[cfg(target_os = "linux")]
    pub is_wayland_session: bool,
}

impl PlatformBackdropContext {
    #[cfg(target_os = "linux")]
    pub fn from_linux_probe(probe: linux::LinuxProbeResult) -> Self {
        let prefers_capture = matches!(
            probe.strategy,
            policy::LinuxBackdropStrategy::CaptureFallback
        );
        Self {
            info: BackdropInfo {
                supports_capture_fallback: true,
                prefers_capture_fallback: prefers_capture,
            },
            is_wayland_session: probe.is_wayland_session,
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn native_default() -> Self {
        Self {
            info: BackdropInfo {
                supports_capture_fallback: false,
                prefers_capture_fallback: false,
            },
        }
    }
}

pub fn apply_backdrop(window: &WebviewWindow, settings: &AppSettings) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::apply(window, settings)
    }

    #[cfg(target_os = "windows")]
    {
        windows::apply(window, settings)
    }

    #[cfg(target_os = "linux")]
    {
        linux::apply(window, settings)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = (window, settings);
        Ok(())
    }
}
