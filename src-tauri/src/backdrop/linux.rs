#[cfg(target_os = "linux")]
use crate::backdrop::policy::{
    compute_crop_rect, select_linux_strategy, should_prefer_xwayland, LinuxBackdropStrategy,
    LinuxEnvSnapshot, MonitorRect, WindowRect,
};
#[cfg(target_os = "linux")]
use crate::config::AppSettings;
#[cfg(target_os = "linux")]
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
#[cfg(target_os = "linux")]
use futures_util::StreamExt;
#[cfg(target_os = "linux")]
use image::{imageops::FilterType, DynamicImage, ImageFormat, RgbImage};
#[cfg(target_os = "linux")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(target_os = "linux")]
use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::io::Cursor;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(target_os = "linux")]
use std::time::Duration;
#[cfg(target_os = "linux")]
use tauri::WebviewWindow;
#[cfg(target_os = "linux")]
use x11rb::connection::Connection as X11Connection;
#[cfg(target_os = "linux")]
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as XProtoExt, ImageFormat as X11ImageFormat, PropMode,
};
#[cfg(target_os = "linux")]
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

#[cfg(target_os = "linux")]
static PORTAL_TOKEN_COUNTER: AtomicU64 = AtomicU64::new(1);

#[cfg(target_os = "linux")]
#[derive(Debug, Clone)]
pub struct LinuxProbeResult {
    pub strategy: LinuxBackdropStrategy,
    pub is_wayland_session: bool,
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
/// Inspects the active display session and compositor, preferring XWayland on
/// Wayland sessions where `DISPLAY` is available so global window coordinates,
/// saved position restoration, cursor-anchored popovers, X11 blur hints on KWin,
/// and exact desktop screenshot cropping all work reliably.
#[cfg(target_os = "linux")]
pub fn prepare_display_backend() -> LinuxProbeResult {
    let session_type = std::env::var("XDG_SESSION_TYPE").ok();
    let has_wayland_display = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let current_desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
    let has_x11_display = std::env::var_os("DISPLAY").is_some();

    let x11_compositor_name = if has_x11_display {
        probe_x11_compositor_name()
    } else {
        None
    };

    let env_snapshot = LinuxEnvSnapshot {
        session_type,
        has_wayland_display,
        current_desktop,
        has_x11_display,
        x11_compositor_name,
    };

    let is_wayland_session = env_snapshot.is_wayland();
    let strategy = select_linux_strategy(&env_snapshot);

    if std::env::var_os("GDK_BACKEND").is_none() && should_prefer_xwayland(&env_snapshot) {
        // SAFETY: Called once at process startup in main() before any threads or GTK init.
        unsafe {
            std::env::set_var("GDK_BACKEND", "x11");
        }
    }

    LinuxProbeResult {
        strategy,
        is_wayland_session,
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
pub fn apply(window: &WebviewWindow, settings: &AppSettings) -> Result<(), String> {
    if let Some(xid) = extract_x11_window_id(window) {
        let _ = apply_x11_blur_hint(xid, settings.blur_strength > 0);
    }
    Ok(())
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
pub fn capture_window_backdrop(
    window: WindowRect,
    virtual_desktop: MonitorRect,
    is_wayland_session: bool,
) -> Result<String, String> {
    let cropped = if is_wayland_session {
        capture_via_portal(window, virtual_desktop)?
    } else {
        capture_via_x11(window, virtual_desktop)
            .or_else(|_| capture_via_portal(window, virtual_desktop))?
    };

    encode_preview_png(cropped)
}

#[cfg(target_os = "linux")]
fn encode_preview_png(img: DynamicImage) -> Result<String, String> {
    let max_dim = 480u32;
    let resized = if img.width() > max_dim || img.height() > max_dim {
        img.resize(max_dim, max_dim, FilterType::Triangle)
    } else {
        img
    };

    let mut bytes = Cursor::new(Vec::new());
    resized
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|e| format!("failed to encode backdrop PNG: {e}"))?;

    Ok(format!(
        "data:image/png;base64,{}",
        BASE64.encode(bytes.into_inner())
    ))
}

#[cfg(target_os = "linux")]
fn capture_via_x11(
    window: WindowRect,
    virtual_desktop: MonitorRect,
) -> Result<DynamicImage, String> {
    let (conn, screen_num) = x11rb::connect(None).map_err(|e| format!("x11 connect: {e}"))?;
    let screen = &conn.setup().roots[screen_num];
    let root_w = screen.width_in_pixels as u32;
    let root_h = screen.height_in_pixels as u32;

    let crop = compute_crop_rect(window, virtual_desktop, root_w, root_h)
        .ok_or_else(|| "window outside X11 root bounds".to_string())?;

    let reply = conn
        .get_image(
            X11ImageFormat::Z_PIXMAP,
            screen.root,
            crop.x as i16,
            crop.y as i16,
            crop.width as u16,
            crop.height as u16,
            u32::MAX,
        )
        .map_err(|e| format!("x11 get_image request failed: {e}"))?
        .reply()
        .map_err(|e| format!("x11 get_image reply failed: {e}"))?;

    if reply.depth < 24 || reply.data.len() < (crop.width * crop.height * 4) as usize {
        return Err(format!("unsupported X11 image depth: {}", reply.depth));
    }

    let mut rgb = RgbImage::new(crop.width, crop.height);
    for (idx, pixel) in rgb.pixels_mut().enumerate() {
        let offset = idx * 4;
        let b = reply.data[offset];
        let g = reply.data[offset + 1];
        let r = reply.data[offset + 2];
        *pixel = image::Rgb([r, g, b]);
    }

    Ok(DynamicImage::ImageRgb8(rgb))
}

#[cfg(target_os = "linux")]
fn capture_via_portal(
    window: WindowRect,
    virtual_desktop: MonitorRect,
) -> Result<DynamicImage, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("tokio runtime init failed: {e}"))?;

    let uri = rt.block_on(portal_screenshot_uri())?;
    let path = file_uri_to_path(&uri)?;
    let loaded = image::open(&path).map_err(|e| format!("failed to open portal screenshot: {e}"));
    let _ = std::fs::remove_file(&path);
    let full_img = loaded?;

    let crop = compute_crop_rect(window, virtual_desktop, full_img.width(), full_img.height())
        .ok_or_else(|| "window outside desktop screenshot bounds".to_string())?;

    Ok(full_img.crop_imm(crop.x, crop.y, crop.width, crop.height))
}

#[cfg(target_os = "linux")]
async fn portal_screenshot_uri() -> Result<String, String> {
    let conn = zbus::Connection::session()
        .await
        .map_err(|e| format!("D-Bus session connect failed: {e}"))?;

    let unique_name = conn
        .unique_name()
        .ok_or_else(|| "D-Bus connection missing unique name".to_string())?
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_");

    let token_id = PORTAL_TOKEN_COUNTER.fetch_add(1, Ordering::Relaxed);
    let token = format!("frosted_shot_{}_{}", std::process::id(), token_id);
    let request_path = format!("/org/freedesktop/portal/desktop/request/{unique_name}/{token}");

    let request_proxy = zbus::Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        request_path.as_str(),
        "org.freedesktop.portal.Request",
    )
    .await
    .map_err(|e| format!("portal request proxy failed: {e}"))?;

    let mut response_stream = request_proxy
        .receive_signal("Response")
        .await
        .map_err(|e| format!("portal signal subscribe failed: {e}"))?;

    let screenshot_proxy = zbus::Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Screenshot",
    )
    .await
    .map_err(|e| format!("portal screenshot proxy failed: {e}"))?;

    let mut options: HashMap<&str, Value<'_>> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    options.insert("interactive", Value::from(false));
    options.insert("modal", Value::from(false));

    let _handle: OwnedObjectPath = screenshot_proxy
        .call("Screenshot", &("", options))
        .await
        .map_err(|e| format!("portal Screenshot call failed: {e}"))?;

    let signal = tokio::time::timeout(Duration::from_secs(6), response_stream.next())
        .await
        .map_err(|_| "portal Screenshot timed out".to_string())?
        .ok_or_else(|| "portal Screenshot stream closed".to_string())?;

    let (response_code, results): (u32, HashMap<String, OwnedValue>) = signal
        .body()
        .deserialize()
        .map_err(|e| format!("portal response decode failed: {e}"))?;

    if response_code != 0 {
        return Err(format!(
            "portal Screenshot cancelled or denied (code {response_code})"
        ));
    }

    let uri_val = results
        .get("uri")
        .ok_or_else(|| "portal response missing uri".to_string())?;
    let uri: String = uri_val
        .try_clone()
        .map_err(|e| e.to_string())?
        .try_into()
        .map_err(|e| format!("portal uri conversion failed: {e}"))?;

    Ok(uri)
}

#[cfg(target_os = "linux")]
fn file_uri_to_path(uri: &str) -> Result<PathBuf, String> {
    let raw = uri
        .strip_prefix("file://")
        .ok_or_else(|| format!("unexpected portal URI: {uri}"))?;

    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or_default();
            if let Ok(val) = u8::from_str_radix(hex, 16) {
                decoded.push(val);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }

    let path_str = String::from_utf8(decoded).map_err(|e| format!("invalid UTF-8 path: {e}"))?;
    Ok(PathBuf::from(path_str))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn decodes_percent_encoded_portal_file_uri() {
        let path = file_uri_to_path("file:///home/user/My%20Pictures/Screenshot%201.png")
            .expect("decode path");
        assert_eq!(
            path,
            PathBuf::from("/home/user/My Pictures/Screenshot 1.png")
        );
    }
}
