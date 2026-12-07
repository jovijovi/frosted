#[cfg(target_os = "linux")]
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
#[cfg(target_os = "linux")]
use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::sync::{Mutex, OnceLock};
#[cfg(target_os = "linux")]
use tauri::WebviewWindow;
#[cfg(target_os = "linux")]
use wayland_backend::client::ObjectId;
#[cfg(target_os = "linux")]
use wayland_backend::sys::client::Backend;
#[cfg(target_os = "linux")]
use wayland_client::protocol::{wl_compositor, wl_region, wl_registry, wl_surface};
#[cfg(target_os = "linux")]
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
#[cfg(target_os = "linux")]
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1, ext_background_effect_surface_v1,
};
#[cfg(target_os = "linux")]
use wayland_protocols_plasma::blur::client::{org_kde_kwin_blur, org_kde_kwin_blur_manager};

/// Large surface-local region extent clipped by the Wayland compositor to the
/// surface size without risking integer overflow under high fractional scaling.
#[cfg(target_os = "linux")]
const FULL_SURFACE_EXTENT: i32 = 1_000_000;

#[cfg(target_os = "linux")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WaylandGlobalProbe {
    pub has_ext_background_effect: bool,
    pub has_kwin_blur: bool,
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct ProbeDispatchState {
    ext_manager: Option<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1>,
    ext_supports_blur: bool,
    has_kwin_blur: bool,
}

#[cfg(target_os = "linux")]
impl Dispatch<wl_registry::WlRegistry, ()> for ProbeDispatchState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "ext_background_effect_manager_v1" if state.ext_manager.is_none() => {
                    state.ext_manager = Some(registry.bind::<
                        ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
                        _,
                        _,
                    >(name, version.min(1), qh, ()));
                }
                "org_kde_kwin_blur_manager" => state.has_kwin_blur = true,
                _ => {}
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl Dispatch<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1, ()>
    for ProbeDispatchState
{
    fn event(
        state: &mut Self,
        _proxy: &ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities {
            flags: WEnum::Value(caps),
        } = event
        {
            state.ext_supports_blur =
                caps.contains(ext_background_effect_manager_v1::Capability::Blur);
        }
    }
}

#[cfg(target_os = "linux")]
pub fn probe_wayland_globals() -> WaylandGlobalProbe {
    let Ok(conn) = Connection::connect_to_env() else {
        return WaylandGlobalProbe::default();
    };
    let display = conn.display();
    let mut queue = conn.new_event_queue::<ProbeDispatchState>();
    let qh = queue.handle();
    let _registry = display.get_registry(&qh, ());
    let mut state = ProbeDispatchState::default();
    // Roundtrip 1 discovers globals and binds ext_background_effect_manager_v1.
    let _ = queue.roundtrip(&mut state);
    // Roundtrip 2 receives ext_background_effect_manager_v1::capabilities events.
    if state.ext_manager.is_some() {
        let _ = queue.roundtrip(&mut state);
        if let Some(mgr) = state.ext_manager.take() {
            mgr.destroy();
            let _ = conn.flush();
        }
    }

    WaylandGlobalProbe {
        has_ext_background_effect: state.ext_supports_blur,
        has_kwin_blur: state.has_kwin_blur,
    }
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct BlurBindState {
    compositor: Option<wl_compositor::WlCompositor>,
    ext_manager: Option<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1>,
    ext_supports_blur: bool,
    kwin_manager: Option<org_kde_kwin_blur_manager::OrgKdeKwinBlurManager>,
}

#[cfg(target_os = "linux")]
impl Dispatch<wl_registry::WlRegistry, ()> for BlurBindState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" if state.compositor.is_none() => {
                    state.compositor = Some(
                        registry.bind::<wl_compositor::WlCompositor, _, _>(
                            name,
                            version.min(4),
                            qh,
                            (),
                        ),
                    );
                }
                "ext_background_effect_manager_v1" if state.ext_manager.is_none() => {
                    state.ext_manager = Some(registry.bind::<
                        ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
                        _,
                        _,
                    >(name, version.min(1), qh, ()));
                }
                "org_kde_kwin_blur_manager" if state.kwin_manager.is_none() => {
                    state.kwin_manager = Some(registry.bind::<
                        org_kde_kwin_blur_manager::OrgKdeKwinBlurManager,
                        _,
                        _,
                    >(name, version.min(1), qh, ()));
                }
                _ => {}
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl Dispatch<wl_compositor::WlCompositor, ()> for BlurBindState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_compositor::WlCompositor,
        _event: wl_compositor::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(target_os = "linux")]
impl Dispatch<wl_region::WlRegion, ()> for BlurBindState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_region::WlRegion,
        _event: wl_region::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(target_os = "linux")]
impl Dispatch<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1, ()> for BlurBindState {
    fn event(
        state: &mut Self,
        _proxy: &ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities {
            flags: WEnum::Value(caps),
        } = event
        {
            state.ext_supports_blur =
                caps.contains(ext_background_effect_manager_v1::Capability::Blur);
        }
    }
}

#[cfg(target_os = "linux")]
impl Dispatch<ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1, ()> for BlurBindState {
    fn event(
        _state: &mut Self,
        _proxy: &ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
        _event: ext_background_effect_surface_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(target_os = "linux")]
impl Dispatch<org_kde_kwin_blur_manager::OrgKdeKwinBlurManager, ()> for BlurBindState {
    fn event(
        _state: &mut Self,
        _proxy: &org_kde_kwin_blur_manager::OrgKdeKwinBlurManager,
        _event: org_kde_kwin_blur_manager::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(target_os = "linux")]
impl Dispatch<org_kde_kwin_blur::OrgKdeKwinBlur, ()> for BlurBindState {
    fn event(
        _state: &mut Self,
        _proxy: &org_kde_kwin_blur::OrgKdeKwinBlur,
        _event: org_kde_kwin_blur::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(target_os = "linux")]
struct WaylandSurfaceBlur {
    surface_ptr: usize,
    conn: Connection,
    queue: wayland_client::EventQueue<BlurBindState>,
    state: BlurBindState,
    surface: wl_surface::WlSurface,
    ext_surface: Option<ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1>,
    kwin_blur: Option<org_kde_kwin_blur::OrgKdeKwinBlur>,
}

#[cfg(target_os = "linux")]
impl Drop for WaylandSurfaceBlur {
    fn drop(&mut self) {
        if let Some(ext) = self.ext_surface.take() {
            ext.destroy();
        }
        if let Some(kwin) = self.kwin_blur.take() {
            kwin.release();
        }
        if let Some(mgr) = self.state.ext_manager.take() {
            mgr.destroy();
        }
        let _ = self.conn.flush();
    }
}

// SAFETY: Access is serialized through a single Mutex; all Wayland protocol calls
// execute exclusively while holding that lock.
#[cfg(target_os = "linux")]
unsafe impl Send for WaylandSurfaceBlur {}

/// Keyed by window label (e.g., `"main"`) so GTK3 recreating `wl_surface` on hide/show
/// replaces and tears down the prior protocol objects cleanly without leaking.
#[cfg(target_os = "linux")]
static WAYLAND_SURFACES: OnceLock<Mutex<HashMap<String, WaylandSurfaceBlur>>> = OnceLock::new();

#[cfg(target_os = "linux")]
fn surface_registry() -> &'static Mutex<HashMap<String, WaylandSurfaceBlur>> {
    WAYLAND_SURFACES.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(target_os = "linux")]
pub fn evict_wayland_surface(window: &WebviewWindow) {
    if let Ok(mut map) = surface_registry().lock() {
        map.remove(window.label());
    }
}

#[cfg(target_os = "linux")]
pub fn apply_wayland_blur(window: &WebviewWindow, enabled: bool) -> Result<bool, String> {
    let display_handle = window.display_handle().map_err(|e| e.to_string())?;
    let window_handle = window.window_handle().map_err(|e| e.to_string())?;

    let (RawDisplayHandle::Wayland(wl_disp), RawWindowHandle::Wayland(wl_win)) =
        (display_handle.as_raw(), window_handle.as_raw())
    else {
        return Ok(false);
    };

    let surface_ptr = wl_win.surface.as_ptr() as usize;
    let label = window.label().to_string();
    let mut map = surface_registry().lock().expect("wayland blur lock");

    // If GTK recreated the underlying wl_surface (e.g. after hide/show), drop the stale entry.
    if map.get(&label).is_some_and(|e| e.surface_ptr != surface_ptr) {
        map.remove(&label);
    }

    let entry = match map.entry(label) {
        std::collections::hash_map::Entry::Occupied(o) => o.into_mut(),
        std::collections::hash_map::Entry::Vacant(v) => {
            // SAFETY: Pointers come directly from Tauri/GTK's live window/display handles.
            let backend = unsafe { Backend::from_foreign_display(wl_disp.display.as_ptr().cast()) };
            let conn = Connection::from_backend(backend);
            let obj_id = unsafe {
                ObjectId::from_ptr(
                    wl_surface::WlSurface::interface(),
                    wl_win.surface.as_ptr().cast(),
                )
            }
            .map_err(|e| format!("invalid foreign wl_surface: {e}"))?;
            let surface = wl_surface::WlSurface::from_id(&conn, obj_id)
                .map_err(|e| format!("failed to wrap wl_surface: {e}"))?;

            let mut queue = conn.new_event_queue::<BlurBindState>();
            let qh = queue.handle();
            let _registry = conn.display().get_registry(&qh, ());
            let mut state = BlurBindState::default();
            let _ = queue.roundtrip(&mut state);
            if state.ext_manager.is_some() {
                let _ = queue.roundtrip(&mut state);
            }

            v.insert(WaylandSurfaceBlur {
                surface_ptr,
                conn,
                queue,
                state,
                surface,
                ext_surface: None,
                kwin_blur: None,
            })
        }
    };

    let _ = entry.queue.dispatch_pending(&mut entry.state);
    let qh = entry.queue.handle();

    if entry.state.ext_supports_blur {
        if let Some(ref ext_mgr) = entry.state.ext_manager {
            if entry.ext_surface.is_none() {
                entry.ext_surface = Some(ext_mgr.get_background_effect(&entry.surface, &qh, ()));
            }
            if let Some(ref ext_surface) = entry.ext_surface {
                if enabled {
                    if let Some(ref compositor) = entry.state.compositor {
                        let region = compositor.create_region(&qh, ());
                        region.add(0, 0, FULL_SURFACE_EXTENT, FULL_SURFACE_EXTENT);
                        ext_surface.set_blur_region(Some(&region));
                        region.destroy();
                    }
                } else {
                    ext_surface.set_blur_region(None);
                }
                entry.surface.commit();
                let _ = entry.conn.flush();
                return Ok(true);
            }
        }
    }

    if let Some(ref kwin_mgr) = entry.state.kwin_manager {
        if enabled {
            let blur = entry
                .kwin_blur
                .get_or_insert_with(|| kwin_mgr.create(&entry.surface, &qh, ()));
            blur.set_region(None);
            blur.commit();
        } else {
            kwin_mgr.unset(&entry.surface);
            if let Some(blur) = entry.kwin_blur.take() {
                blur.release();
            }
        }
        entry.surface.commit();
        let _ = entry.conn.flush();
        return Ok(true);
    }

    Ok(false)
}
