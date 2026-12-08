use crate::backdrop::policy::WindowRect;
use crate::control::protocol::{
    resolve_bounds_target, validate_appearance_patch, BoundsRequest, ControlRequest,
    ControlResponse, ControlSnapshot, MonitorInfo, VisibilityAction, WindowRectDto,
};
use crate::{
    apply_settings_patch, apply_settings_to_main_window, emit_state, monitor_rect_from_tauri,
    reset_settings_impl, set_main_visibility, shutdown_and_exit, AppState,
};
use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

pub(crate) fn window_is_native_wayland(window: &WebviewWindow) -> bool {
    #[cfg(target_os = "linux")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        window
            .window_handle()
            .ok()
            .map(|h| matches!(h.as_raw(), RawWindowHandle::Wayland(_)))
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        false
    }
}

pub(crate) fn collect_monitors(window: &WebviewWindow) -> Vec<MonitorInfo> {
    let primary = window.primary_monitor().ok().flatten();
    let primary_key = primary.as_ref().map(|m| {
        (
            m.position().x,
            m.position().y,
            m.size().width,
            m.size().height,
        )
    });

    let Ok(monitors) = window.available_monitors() else {
        return Vec::new();
    };
    monitors
        .into_iter()
        .enumerate()
        .map(|(index, m)| {
            let pos = m.position();
            let size = m.size();
            let is_primary = primary_key
                .map(|pk| pk == (pos.x, pos.y, size.width, size.height))
                .unwrap_or(index == 0);
            MonitorInfo::from_rect(
                index,
                m.name().cloned(),
                monitor_rect_from_tauri(&m),
                is_primary,
            )
        })
        .collect()
}

/// Returns live window geometry only while the window is visible, because unmapped/hidden
/// GTK windows may report placeholder `outer_position`/`outer_size` values.
fn live_visible_window_rect(window: &WebviewWindow) -> Option<WindowRectDto> {
    if !window.is_visible().unwrap_or(false) {
        return None;
    }
    match (window.outer_position().ok(), window.outer_size().ok()) {
        (Some(p), Some(s)) => Some(WindowRectDto {
            x: p.x,
            y: p.y,
            width: s.width,
            height: s.height,
        }),
        _ => None,
    }
}

pub(crate) fn collect_control_snapshot(app: &AppHandle, state: &AppState) -> ControlSnapshot {
    let snap = state.snapshot();
    let (visible, position_supported, window_rect, monitors) =
        if let Some(main) = app.get_webview_window("main") {
            let visible = main.is_visible().unwrap_or(false);
            let position_supported = !window_is_native_wayland(&main);
            let rect = live_visible_window_rect(&main);
            let monitors = collect_monitors(&main);
            (visible, position_supported, rect, monitors)
        } else {
            (false, true, None, Vec::new())
        };

    ControlSnapshot {
        running: true,
        visible,
        position_supported,
        position_applied: None,
        window_rect,
        settings: snap.settings,
        backdrop: snap.backdrop,
        effective_language: snap.effective_language,
        monitors,
        notes: Vec::new(),
        available_textures: None,
        preset_palettes: None,
    }
}

fn apply_main_bounds(
    app: &AppHandle,
    state: &AppState,
    req: &BoundsRequest,
) -> Result<ControlSnapshot, String> {
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    let monitors = collect_monitors(&main);
    let current_settings = state.settings_clone();

    let live_rect = live_visible_window_rect(&main);
    let scale = main.scale_factor().unwrap_or(1.0);
    let current_rect = match live_rect {
        Some(r) => WindowRect {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        },
        None => WindowRect {
            x: current_settings.bounds.x.unwrap_or(0),
            y: current_settings.bounds.y.unwrap_or(0),
            width: (f64::from(current_settings.bounds.width) * scale).round() as u32,
            height: (f64::from(current_settings.bounds.height) * scale).round() as u32,
        },
    };

    let resolved = resolve_bounds_target(
        req,
        current_rect,
        (
            current_settings.bounds.width,
            current_settings.bounds.height,
        ),
        &monitors,
    )?;

    if main.is_fullscreen().unwrap_or(false) || current_settings.bounds.fullscreen {
        let _ = main.set_fullscreen(false);
    }

    let position_supported = !window_is_native_wayland(&main);
    let mut notes = Vec::new();
    let position_applied = if resolved.position_requested {
        if position_supported {
            // Move BEFORE resizing so cross-DPI monitor transitions size accurately on the target monitor.
            let _ = main.set_position(PhysicalPosition::new(resolved.x, resolved.y));
            Some(true)
        } else {
            notes.push(
                "Window position cannot be set programmatically under native Wayland; size was applied."
                    .to_string(),
            );
            Some(false)
        }
    } else {
        None
    };

    if resolved.size_requested || resolved.position_requested {
        // Apply exact pre-computed physical dimensions for the target monitor's scale factor.
        let _ = main.set_size(PhysicalSize::new(
            resolved.physical_width,
            resolved.physical_height,
        ));
    }

    let next_settings = state.update_bounds(
        resolved.logical_width,
        resolved.logical_height,
        if position_supported && resolved.position_requested {
            Some((resolved.x, resolved.y))
        } else {
            None
        },
    );

    let ctx = state.backdrop_context();
    apply_settings_to_main_window(&main, &next_settings, &ctx, false);
    state.save_now();
    emit_state(app, state);

    let mut snap = collect_control_snapshot(app, state);
    snap.position_applied = position_applied;
    snap.notes = notes;
    Ok(snap)
}

fn execute_control_request_on_main(app: &AppHandle, request: ControlRequest) -> ControlResponse {
    let state = app.state::<AppState>();
    match request {
        ControlRequest::GetState => {
            ControlResponse::ok(collect_control_snapshot(app, &state).with_presets())
        }
        ControlRequest::SetVisibility { action } => {
            let target_visible = match action {
                VisibilityAction::Show => true,
                VisibilityAction::Hide => false,
                VisibilityAction::Toggle => {
                    let currently_visible = app
                        .get_webview_window("main")
                        .and_then(|w| w.is_visible().ok())
                        .unwrap_or(false);
                    !currently_visible
                }
            };
            set_main_visibility(app, target_visible);
            ControlResponse::ok(collect_control_snapshot(app, &state))
        }
        ControlRequest::SetAppearance { patch } => {
            if let Err(msg) = validate_appearance_patch(&patch) {
                return ControlResponse::err("invalid_params", msg);
            }
            let _ = apply_settings_patch(app, &state, patch);
            ControlResponse::ok(collect_control_snapshot(app, &state))
        }
        ControlRequest::SetBounds { bounds } => match apply_main_bounds(app, &state, &bounds) {
            Ok(snap) => ControlResponse::ok(snap),
            Err(msg) => ControlResponse::err("invalid_bounds", msg),
        },
        ControlRequest::ResetAppearance => {
            let _ = reset_settings_impl(app, &state);
            ControlResponse::ok(collect_control_snapshot(app, &state))
        }
        ControlRequest::Quit => {
            state.save_now();
            let snap = collect_control_snapshot(app, &state);
            // Delay process exit slightly so the IPC listener flushes this response frame first.
            let exit_handle = app.clone();
            let _ = std::thread::Builder::new()
                .name("frosted-ctl-quit".into())
                .spawn(move || {
                    std::thread::sleep(Duration::from_millis(60));
                    let inner = exit_handle.clone();
                    let _ = exit_handle.run_on_main_thread(move || {
                        let st = inner.state::<AppState>();
                        shutdown_and_exit(&inner, &st);
                    });
                });
            ControlResponse::ok(snap)
        }
    }
}

pub(crate) fn dispatch_control_request(
    app: &AppHandle,
    request: ControlRequest,
) -> ControlResponse {
    let (tx, rx) = mpsc::sync_channel::<ControlResponse>(1);
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || {
        let resp = execute_control_request_on_main(&handle, request);
        let _ = tx.send(resp);
    }) {
        return ControlResponse::err("dispatch_failed", format!("main thread unavailable: {err}"));
    }

    match rx.recv_timeout(Duration::from_secs(4)) {
        Ok(resp) => resp,
        Err(_) => ControlResponse::err("timeout", "timed out waiting for Frosted main thread"),
    }
}
