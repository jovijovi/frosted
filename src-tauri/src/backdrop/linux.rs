#[cfg(target_os = "linux")]
use crate::backdrop::gnome_ext::{
    apply_gnome_extension_blur, probe_extension, GnomeExtensionProbe,
};
#[cfg(target_os = "linux")]
use crate::backdrop::policy::{
    blur_strength_to_gnome_radius, select_linux_strategy, should_prefer_xwayland,
    GnomeExtensionState, LinuxBackdropStrategy, LinuxEnvSnapshot,
};
#[cfg(target_os = "linux")]
use crate::backdrop::wayland::{apply_wayland_blur, evict_wayland_surface, probe_wayland_globals};
#[cfg(target_os = "linux")]
use crate::config::{AppSettings, LinuxBlurMode};
#[cfg(target_os = "linux")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(target_os = "linux")]
use tauri::WebviewWindow;
#[cfg(target_os = "linux")]
use x11rb::connection::Connection as X11Connection;
#[cfg(target_os = "linux")]
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as XProtoExt, PropMode};

#[cfg(target_os = "linux")]
#[derive(Debug, Clone)]
pub struct LinuxProbeResult {
    pub strategy: LinuxBackdropStrategy,
    pub gnome_extension_state: GnomeExtensionState,
    pub gnome_extension_update_available: bool,
}

#[cfg(target_os = "linux")]
fn probe_x11_compositor_name() -> Option<String> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let cm_atom_name = format!("_NET_WM_CM_S{screen_num}");
    let cm_atom = conn
        .intern_atom(false, cm_atom_name.as_bytes())
        .ok()?
        .reply()
        .ok()?
        .atom;
    let owner = conn.get_selection_owner(cm_atom).ok()?.reply().ok()?.owner;
    if owner == x11rb::NONE {
        return None;
    }

    let utf8_string = conn
        .intern_atom(false, b"UTF8_STRING")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let net_wm_name = conn
        .intern_atom(false, b"_NET_WM_NAME")
        .ok()?
        .reply()
        .ok()?
        .atom;

    if let Ok(reply) = conn
        .get_property(false, owner, net_wm_name, utf8_string, 0, 128)
        .ok()
        .and_then(|c| c.reply().ok())
        .ok_or(())
    {
        if !reply.value.is_empty() {
            return Some(String::from_utf8_lossy(&reply.value).trim().to_string());
        }
    }

    if let Ok(reply) = conn
        .get_property(false, owner, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 128)
        .ok()
        .and_then(|c| c.reply().ok())
        .ok_or(())
    {
        if !reply.value.is_empty() {
            return Some(String::from_utf8_lossy(&reply.value).trim().to_string());
        }
    }

    Some("X11 Compositor".to_string())
}

/// Must be called in `main()` BEFORE Tauri initializes GTK/GDK.
/// Probes native Wayland blur protocols (`ext-background-effect-v1`, `org_kde_kwin_blur_manager`)
/// and X11 compositors while respecting explicit `GDK_BACKEND` overrides.
#[cfg(target_os = "linux")]
pub fn prepare_display_backend() -> LinuxProbeResult {
    let mut env_snapshot = LinuxEnvSnapshot {
        session_type: std::env::var("XDG_SESSION_TYPE").ok(),
        has_wayland_display: std::env::var_os("WAYLAND_DISPLAY").is_some(),
        gdk_backend_override: std::env::var("GDK_BACKEND").ok(),
        current_desktop: std::env::var("XDG_CURRENT_DESKTOP").ok(),
        has_ext_background_effect: false,
        has_kwin_blur: false,
        has_x11_display: std::env::var_os("DISPLAY").is_some(),
        x11_compositor_name: None,
    };

    if env_snapshot.is_wayland_session() && !env_snapshot.forces_x11_backend() {
        let probe = probe_wayland_globals();
        env_snapshot.has_ext_background_effect = probe.has_ext_background_effect;
        env_snapshot.has_kwin_blur = probe.has_kwin_blur;
    }

    if env_snapshot.has_x11_display && !env_snapshot.forces_wayland_backend() {
        env_snapshot.x11_compositor_name = probe_x11_compositor_name();
    }

    let strategy = select_linux_strategy(&env_snapshot);

    if should_prefer_xwayland(&env_snapshot) {
        // SAFETY: Called once at process startup in main() before any threads or GTK init.
        unsafe {
            std::env::set_var("GDK_BACKEND", "x11");
        }
    }

    let ext_probe = if strategy == LinuxBackdropStrategy::GnomeShellHost {
        probe_extension()
    } else {
        GnomeExtensionProbe {
            state: GnomeExtensionState::NotInstalled,
            update_available: false,
        }
    };

    LinuxProbeResult {
        strategy,
        gnome_extension_state: ext_probe.state,
        gnome_extension_update_available: ext_probe.update_available,
    }
}

#[cfg(target_os = "linux")]
fn extract_x11_window_id(window: &WebviewWindow) -> Option<u32> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Xlib(xlib) => u32::try_from(xlib.window).ok(),
        RawWindowHandle::Xcb(xcb) => Some(xcb.window.get()),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
fn apply_x11_blur_hint(window_id: u32, enabled: bool) -> Result<(), String> {
    let (conn, _) = x11rb::connect(None).map_err(|e| format!("x11 connect failed: {e}"))?;
    let atom = conn
        .intern_atom(false, b"_KDE_NET_WM_BLUR_BEHIND_REGION")
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?
        .atom;

    if enabled {
        conn.change_property(
            PropMode::REPLACE,
            window_id,
            atom,
            AtomEnum::CARDINAL,
            32,
            0,
            &[],
        )
        .map_err(|e| e.to_string())?;
    } else {
        let _ = conn.delete_property(window_id, atom);
    }
    let _ = conn.flush();
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn on_window_hidden(window: &WebviewWindow) {
    evict_wayland_surface(window);
}

#[cfg(target_os = "linux")]
pub fn apply(
    window: &WebviewWindow,
    settings: &AppSettings,
    strategy: LinuxBackdropStrategy,
) -> Result<(), String> {
    let enabled = settings.blur_strength > 0;

    match strategy {
        LinuxBackdropStrategy::WaylandExtBackgroundEffect
        | LinuxBackdropStrategy::WaylandKWinBlur => {
            apply_wayland_blur(window, enabled).map(|_| ())
        }
        LinuxBackdropStrategy::X11BlurBehind => {
            if let Some(xid) = extract_x11_window_id(window) {
                apply_x11_blur_hint(xid, enabled)
            } else {
                Ok(())
            }
        }
        LinuxBackdropStrategy::GnomeShellHost => {
            let corner_radius = if settings.bounds.fullscreen { 0 } else { 12 };
            match settings.linux_blur_mode {
                LinuxBlurMode::GnomeExtension => {
                    let radius = blur_strength_to_gnome_radius(settings.blur_strength);
                    let _ = apply_gnome_extension_blur(radius, corner_radius, enabled);
                }
                LinuxBlurMode::Standalone => {
                    let _ = apply_gnome_extension_blur(0, corner_radius, false);
                }
            }
            Ok(())
        }
        LinuxBackdropStrategy::StandaloneOnly => {
            if let Some(xid) = extract_x11_window_id(window) {
                let _ = apply_x11_blur_hint(xid, enabled);
            }
            Ok(())
        }
    }
}
