#[cfg(target_os = "macos")]
use crate::backdrop::policy::blur_strength_to_macos_radius;
#[cfg(target_os = "macos")]
use crate::config::AppSettings;
#[cfg(target_os = "macos")]
use std::ffi::{c_char, c_int, c_void};
#[cfg(target_os = "macos")]
use tauri::{
    window::{Effect, EffectState, EffectsBuilder},
    WebviewWindow,
};

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGSMainConnectionID() -> c_int;
    fn CGSSetWindowBackgroundBlurRadius(
        connection: c_int,
        window_number: c_int,
        radius: c_int,
    ) -> c_int;
}

#[cfg(target_os = "macos")]
#[link(name = "objc")]
extern "C" {
    fn sel_registerName(name: *const c_char) -> *mut c_void;
    fn objc_msgSend();
}

#[cfg(target_os = "macos")]
fn set_cgs_blur_radius(window: &WebviewWindow, radius: i32) -> bool {
    let Ok(ns_window) = window.ns_window() else {
        return false;
    };
    if ns_window.is_null() {
        return false;
    }

    unsafe {
        let sel = sel_registerName(c"windowNumber".as_ptr());
        if sel.is_null() {
            return false;
        }
        let msg_send: unsafe extern "C" fn(*mut c_void, *mut c_void) -> isize =
            std::mem::transmute(objc_msgSend as *const ());
        let window_number = msg_send(ns_window, sel);
        if window_number <= 0 {
            return false;
        }
        let connection = CGSMainConnectionID();
        CGSSetWindowBackgroundBlurRadius(connection, window_number as c_int, radius) == 0
    }
}

#[cfg(target_os = "macos")]
pub fn apply(window: &WebviewWindow, settings: &AppSettings) -> Result<(), String> {
    if settings.blur_strength == 0 {
        let _ = window.set_effects(None);
        let _ = set_cgs_blur_radius(window, 0);
        return Ok(());
    }

    // Prefer continuous CoreGraphics Gaussian blur radius (0..64px) without
    // NSVisualEffectView's fixed material frosting masking the intensity slider.
    let radius = blur_strength_to_macos_radius(settings.blur_strength);
    if set_cgs_blur_radius(window, radius) {
        let _ = window.set_effects(None);
        return Ok(());
    }

    // Fallback to standard NSVisualEffectView vibrancy if CGS blur isn't accepted.
    let corner_radius = if settings.bounds.fullscreen {
        0.0
    } else {
        12.0
    };
    let effects = EffectsBuilder::new()
        .effect(Effect::UnderWindowBackground)
        .state(EffectState::Active)
        .radius(corner_radius)
        .build();

    window
        .set_effects(effects)
        .map_err(|e| format!("failed to apply macOS vibrancy: {e}"))
}
