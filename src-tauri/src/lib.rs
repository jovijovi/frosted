pub mod backdrop;
pub mod config;
pub mod tray;

use crate::backdrop::{
    apply_backdrop,
    policy::{clamp_rect_in_monitor, compute_popover_position, MonitorRect, WindowRect},
    BackdropInfo, PlatformBackdropContext,
};
use crate::config::{
    resolve_language, AppSettings, LinuxFallbackMode, ResolvedLanguage, SettingsPatch,
    SettingsStore, MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH,
};
use crate::tray::{
    setup_tray, TrayState, MENU_ALWAYS_ON_TOP, MENU_FULLSCREEN, MENU_OPEN_SETTINGS, MENU_QUIT,
    MENU_TOGGLE_VISIBLE,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, State,
    WebviewWindow, WindowEvent,
};

const EVENT_SETTINGS_CHANGED: &str = "frosted://settings-changed";
const EVENT_BACKDROP_UPDATED: &str = "frosted://backdrop-updated";
const EVENT_CAPTURE_ERROR: &str = "frosted://capture-error";
const POPOVER_LOGICAL_WIDTH: f64 = 292.0;
const POPOVER_LOGICAL_HEIGHT_NATIVE: f64 = 336.0;
const POPOVER_LOGICAL_HEIGHT_LINUX: f64 = 420.0;

#[derive(Debug, Clone, Serialize)]
pub struct StateSnapshot {
    pub settings: AppSettings,
    pub backdrop: BackdropInfo,
    pub effective_language: ResolvedLanguage,
}

#[derive(Debug, Clone, Serialize)]
struct BackdropPayload {
    data_url: Option<String>,
}

struct Debouncer {
    tx: mpsc::Sender<()>,
}

impl Debouncer {
    fn new<F>(delay: Duration, action: F) -> Self
    where
        F: Fn() + Send + 'static,
    {
        let (tx, rx) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                loop {
                    match rx.recv_timeout(delay) {
                        Ok(()) => continue,
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            action();
                            break;
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            }
        });
        Self { tx }
    }

    fn trigger(&self) {
        let _ = self.tx.send(());
    }
}

pub struct AppState {
    settings: Mutex<AppSettings>,
    config_path: PathBuf,
    backdrop_ctx: PlatformBackdropContext,
    capture_in_flight: Arc<AtomicBool>,
    save_debouncer: Mutex<Option<Debouncer>>,
    capture_debouncer: Mutex<Option<Debouncer>>,
}

impl AppState {
    fn snapshot(&self) -> StateSnapshot {
        let settings = self.settings.lock().expect("settings lock").clone();
        let effective_language = resolve_language(settings.language);
        StateSnapshot {
            settings,
            backdrop: self.backdrop_ctx.info.clone(),
            effective_language,
        }
    }

    fn save_now(&self) {
        let settings = self.settings.lock().expect("settings lock").clone();
        let _ = SettingsStore::save(&self.config_path, &settings);
    }

    fn trigger_save(&self) {
        if let Ok(guard) = self.save_debouncer.lock() {
            if let Some(d) = guard.as_ref() {
                d.trigger();
            }
        }
    }

    fn trigger_capture(&self) {
        if let Ok(guard) = self.capture_debouncer.lock() {
            if let Some(d) = guard.as_ref() {
                d.trigger();
            }
        }
    }

    fn should_auto_capture(&self, settings: &AppSettings) -> bool {
        self.backdrop_ctx.info.prefers_capture_fallback
            && settings.linux_fallback_mode == LinuxFallbackMode::AutoCapture
            && settings.blur_strength > 0
    }
}

fn emit_state(app: &AppHandle, state: &AppState) {
    let snapshot = state.snapshot();
    if let Some(tray_state) = app.try_state::<TrayState<tauri::Wry>>() {
        if let Ok(guard) = tray_state.0.lock() {
            if let Some(handles) = guard.as_ref() {
                handles.sync(&snapshot.settings);
            }
        }
    }
    let _ = app.emit(EVENT_SETTINGS_CHANGED, &snapshot);
}

fn apply_settings_to_main_window(
    window: &WebviewWindow,
    settings: &AppSettings,
    sync_fullscreen: bool,
) {
    let _ = window.set_min_size(Some(LogicalSize::new(
        f64::from(MIN_WINDOW_WIDTH),
        f64::from(MIN_WINDOW_HEIGHT),
    )));
    let _ = window.set_always_on_top(settings.always_on_top);
    if sync_fullscreen {
        let current_fs = window.is_fullscreen().unwrap_or(false);
        if current_fs != settings.bounds.fullscreen {
            let _ = window.set_fullscreen(settings.bounds.fullscreen);
        }
    }
    let _ = apply_backdrop(window, settings);
}

fn monitor_rect_from_tauri(monitor: &tauri::Monitor) -> MonitorRect {
    let pos = monitor.position();
    let size = monitor.size();
    MonitorRect {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
        scale_factor: monitor.scale_factor(),
    }
}

#[cfg(target_os = "linux")]
fn virtual_desktop_bounds(window: &WebviewWindow) -> Option<MonitorRect> {
    let monitors = window.available_monitors().ok()?;
    if monitors.is_empty() {
        return window
            .current_monitor()
            .ok()
            .flatten()
            .map(|m| monitor_rect_from_tauri(&m));
    }

    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    let mut primary_scale = 1.0;

    for (idx, m) in monitors.iter().enumerate() {
        let pos = m.position();
        let size = m.size();
        if idx == 0 {
            primary_scale = m.scale_factor();
        }
        min_x = min_x.min(pos.x);
        min_y = min_y.min(pos.y);
        max_x = max_x.max(pos.x + size.width as i32);
        max_y = max_y.max(pos.y + size.height as i32);
    }

    if max_x <= min_x || max_y <= min_y {
        return None;
    }

    Some(MonitorRect {
        x: min_x,
        y: min_y,
        width: (max_x - min_x) as u32,
        height: (max_y - min_y) as u32,
        scale_factor: primary_scale,
    })
}

fn rect_visible_on_any_monitor(window: &WebviewWindow, rect: WindowRect) -> bool {
    let Ok(monitors) = window.available_monitors() else {
        return false;
    };
    let cx = rect.x + (rect.width as i32 / 2);
    let cy = rect.y + (rect.height as i32 / 2);
    monitors.iter().any(|m| {
        let p = m.position();
        let s = m.size();
        cx >= p.x && cx < p.x + s.width as i32 && cy >= p.y && cy < p.y + s.height as i32
    })
}

fn find_monitor_for_point(window: &WebviewWindow, x: i32, y: i32) -> Option<MonitorRect> {
    if let Ok(monitors) = window.available_monitors() {
        for m in monitors {
            let r = monitor_rect_from_tauri(&m);
            if x >= r.x && x < r.x + r.width as i32 && y >= r.y && y < r.y + r.height as i32 {
                return Some(r);
            }
        }
    }
    window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
        .map(|m| monitor_rect_from_tauri(&m))
}

fn open_popover_impl(
    app: &AppHandle,
    cursor_client_x: Option<f64>,
    cursor_client_y: Option<f64>,
) -> Result<(), String> {
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    let settings_win = app
        .get_webview_window("settings")
        .ok_or_else(|| "settings window not found".to_string())?;
    let state = app.state::<AppState>();

    let popover_h = if state.backdrop_ctx.info.supports_capture_fallback {
        POPOVER_LOGICAL_HEIGHT_LINUX
    } else {
        POPOVER_LOGICAL_HEIGHT_NATIVE
    };

    let scale = main.scale_factor().unwrap_or(1.0);
    let _ = settings_win.set_size(LogicalSize::new(POPOVER_LOGICAL_WIDTH, popover_h));

    let main_pos = main
        .outer_position()
        .unwrap_or(PhysicalPosition::new(100, 100));
    let main_size = main
        .outer_size()
        .unwrap_or(tauri::PhysicalSize::new(420, 300));

    let (cursor_phys_x, cursor_phys_y) = match (cursor_client_x, cursor_client_y) {
        (Some(cx), Some(cy)) => (
            main_pos.x + (cx * scale).round() as i32,
            main_pos.y + (cy * scale).round() as i32,
        ),
        _ => (
            main_pos.x + (main_size.width as i32 / 2),
            main_pos.y + (main_size.height as i32 / 2),
        ),
    };

    if let Some(monitor) = find_monitor_for_point(&main, cursor_phys_x, cursor_phys_y) {
        let pop_w_phys = (POPOVER_LOGICAL_WIDTH * monitor.scale_factor).round() as u32;
        let pop_h_phys = (popover_h * monitor.scale_factor).round() as u32;
        let (px, py) = compute_popover_position(
            cursor_phys_x,
            cursor_phys_y,
            pop_w_phys,
            pop_h_phys,
            monitor,
        );
        let _ = settings_win.set_position(PhysicalPosition::new(px, py));
    } else {
        let _ = settings_win.set_position(LogicalPosition::new(120.0, 120.0));
    }

    let _ = settings_win.set_always_on_top(true);
    let _ = settings_win.show();
    let _ = settings_win.set_focus();
    emit_state(app, &state);
    Ok(())
}

fn set_fullscreen_state(app: &AppHandle, state: &AppState, next_fs: bool) -> StateSnapshot {
    let settings = {
        let mut guard = state.settings.lock().expect("settings lock");
        guard.bounds.fullscreen = next_fs;
        guard.clone()
    };

    if let Some(main) = app.get_webview_window("main") {
        let _ = main.set_fullscreen(next_fs);
        apply_settings_to_main_window(&main, &settings, false);
    }

    state.save_now();
    emit_state(app, state);

    if state.should_auto_capture(&settings) {
        state.trigger_capture();
    }

    state.snapshot()
}

#[cfg(target_os = "linux")]
fn run_linux_capture(app: AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().expect("settings lock").clone();

    if !state.backdrop_ctx.info.supports_capture_fallback {
        return;
    }

    if settings.linux_fallback_mode == LinuxFallbackMode::FrostOnly || settings.blur_strength == 0 {
        let _ = app.emit(EVENT_BACKDROP_UPDATED, BackdropPayload { data_url: None });
        return;
    }

    if state
        .capture_in_flight
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let in_flight = Arc::clone(&state.capture_in_flight);
    let is_wayland = state.backdrop_ctx.is_wayland_session;

    std::thread::spawn(move || {
        struct VisibilityGuard {
            in_flight: Arc<AtomicBool>,
            main: Option<WebviewWindow>,
            settings: Option<WebviewWindow>,
            restore_main: bool,
            restore_settings: bool,
        }

        impl Drop for VisibilityGuard {
            fn drop(&mut self) {
                if self.restore_main {
                    if let Some(ref w) = self.main {
                        let _ = w.show();
                    }
                }
                if self.restore_settings {
                    if let Some(ref w) = self.settings {
                        let _ = w.show();
                    }
                }
                // Let XWayland/compositor map/configure events settle before re-enabling
                // move/resize capture triggers so showing the window never loops.
                std::thread::sleep(Duration::from_millis(160));
                self.in_flight.store(false, Ordering::SeqCst);
            }
        }

        let main = app.get_webview_window("main");
        let settings_win = app.get_webview_window("settings");

        let Some(ref main_win) = main else {
            in_flight.store(false, Ordering::SeqCst);
            return;
        };

        let was_main_visible = main_win.is_visible().unwrap_or(true);
        let was_settings_visible = settings_win
            .as_ref()
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false);

        if !was_main_visible {
            in_flight.store(false, Ordering::SeqCst);
            return;
        }

        let Ok(pos) = main_win.outer_position() else {
            in_flight.store(false, Ordering::SeqCst);
            return;
        };
        let Ok(size) = main_win.outer_size() else {
            in_flight.store(false, Ordering::SeqCst);
            return;
        };
        let Some(vdesktop) = virtual_desktop_bounds(main_win) else {
            in_flight.store(false, Ordering::SeqCst);
            return;
        };

        let _guard = VisibilityGuard {
            in_flight: Arc::clone(&in_flight),
            main: main.clone(),
            settings: settings_win.clone(),
            restore_main: was_main_visible,
            restore_settings: was_settings_visible,
        };

        if was_settings_visible {
            if let Some(ref w) = settings_win {
                let _ = w.hide();
            }
        }
        let _ = main_win.hide();

        std::thread::sleep(Duration::from_millis(120));

        let win_rect = WindowRect {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
        };

        match crate::backdrop::linux::capture_window_backdrop(win_rect, vdesktop, is_wayland) {
            Ok(data_url) => {
                let _ = app.emit(
                    EVENT_BACKDROP_UPDATED,
                    BackdropPayload {
                        data_url: Some(data_url),
                    },
                );
            }
            Err(err) => {
                let _ = app.emit(EVENT_CAPTURE_ERROR, err);
            }
        }
    });
}

#[cfg(not(target_os = "linux"))]
fn run_linux_capture(_app: AppHandle) {}

#[tauri::command]
fn get_state(state: State<'_, AppState>) -> StateSnapshot {
    state.snapshot()
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<StateSnapshot, String> {
    let prev_mode;
    let prev_blur;
    let next_settings = {
        let mut guard = state.settings.lock().expect("settings lock");
        prev_mode = guard.linux_fallback_mode;
        prev_blur = guard.blur_strength;
        *guard = guard.apply_patch(patch.clone());
        guard.clone()
    };

    if let Some(main) = app.get_webview_window("main") {
        apply_settings_to_main_window(&main, &next_settings, patch.fullscreen.is_some());
    }

    state.save_now();
    emit_state(&app, &state);

    if state.backdrop_ctx.info.supports_capture_fallback {
        let should_clear = next_settings.linux_fallback_mode == LinuxFallbackMode::FrostOnly
            || next_settings.blur_strength == 0;
        let explicitly_selected_auto = patch.linux_fallback_mode == Some(LinuxFallbackMode::AutoCapture)
            && prev_mode != LinuxFallbackMode::AutoCapture
            && next_settings.blur_strength > 0;
        let woke_from_zero = prev_blur == 0 && state.should_auto_capture(&next_settings);

        if should_clear {
            let _ = app.emit(EVENT_BACKDROP_UPDATED, BackdropPayload { data_url: None });
        } else if explicitly_selected_auto || woke_from_zero {
            run_linux_capture(app.clone());
        }
    }

    Ok(state.snapshot())
}

#[tauri::command]
fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> StateSnapshot {
    let prev_cleared;
    let next_settings = {
        let mut guard = state.settings.lock().expect("settings lock");
        prev_cleared =
            guard.linux_fallback_mode == LinuxFallbackMode::FrostOnly || guard.blur_strength == 0;
        *guard = guard.reset_appearance_keeping_bounds();
        guard.clone()
    };

    if let Some(main) = app.get_webview_window("main") {
        apply_settings_to_main_window(&main, &next_settings, false);
    }

    state.save_now();
    emit_state(&app, &state);

    if prev_cleared && state.should_auto_capture(&next_settings) {
        run_linux_capture(app);
    }

    state.snapshot()
}

#[tauri::command]
fn open_settings_popover(
    app: AppHandle,
    cursor_x: Option<f64>,
    cursor_y: Option<f64>,
) -> Result<(), String> {
    open_popover_impl(&app, cursor_x, cursor_y)
}

#[tauri::command]
fn resize_settings_popover(app: AppHandle, height: f64) {
    let Some(settings_win) = app.get_webview_window("settings") else {
        return;
    };
    let clamped_h = height.clamp(220.0, 620.0);
    let _ = settings_win.set_size(LogicalSize::new(POPOVER_LOGICAL_WIDTH, clamped_h));

    if let Ok(pos) = settings_win.outer_position() {
        if let Some(monitor) = find_monitor_for_point(&settings_win, pos.x, pos.y) {
            let w_phys = (POPOVER_LOGICAL_WIDTH * monitor.scale_factor).round() as u32;
            let h_phys = (clamped_h * monitor.scale_factor).round() as u32;
            let (cx, cy) = clamp_rect_in_monitor(pos.x, pos.y, w_phys, h_phys, monitor);
            if cx != pos.x || cy != pos.y {
                let _ = settings_win.set_position(PhysicalPosition::new(cx, cy));
            }
        }
    }
}

#[tauri::command]
fn close_settings_popover(app: AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn toggle_fullscreen(app: AppHandle, state: State<'_, AppState>) -> Result<StateSnapshot, String> {
    let next_fs = !state.settings.lock().expect("settings lock").bounds.fullscreen;
    Ok(set_fullscreen_state(&app, &state, next_fs))
}

#[tauri::command]
fn refresh_backdrop(app: AppHandle) {
    run_linux_capture(app);
}

#[tauri::command]
fn quit_app(app: AppHandle, state: State<'_, AppState>) {
    state.save_now();
    app.exit(0);
}

fn handle_tray_action(app: &AppHandle, action_id: &str) {
    match action_id {
        MENU_TOGGLE_VISIBLE => {
            if let Some(main) = app.get_webview_window("main") {
                let visible = main.is_visible().unwrap_or(true);
                if visible {
                    let _ = main.hide();
                    if let Some(settings_win) = app.get_webview_window("settings") {
                        let _ = settings_win.hide();
                    }
                } else {
                    let _ = main.show();
                    let _ = main.unminimize();
                    let _ = main.set_focus();
                }
            }
        }
        MENU_OPEN_SETTINGS => {
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.show();
            }
            let _ = open_popover_impl(app, None, None);
        }
        MENU_ALWAYS_ON_TOP => {
            let state = app.state::<AppState>();
            let next_settings = {
                let mut guard = state.settings.lock().expect("settings lock");
                guard.always_on_top = !guard.always_on_top;
                guard.clone()
            };
            if let Some(main) = app.get_webview_window("main") {
                apply_settings_to_main_window(&main, &next_settings, false);
            }
            state.save_now();
            emit_state(app, &state);
        }
        MENU_FULLSCREEN => {
            let state = app.state::<AppState>();
            let next_fs = !state.settings.lock().expect("settings lock").bounds.fullscreen;
            let _ = set_fullscreen_state(app, &state, next_fs);
        }
        MENU_QUIT => {
            let state = app.state::<AppState>();
            state.save_now();
            app.exit(0);
        }
        _ => {}
    }
}

pub fn run(backdrop_ctx: PlatformBackdropContext) {
    tauri::Builder::default()
        .setup(move |app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let config_path = config_dir.join("settings.json");
            let initial_settings = SettingsStore::load(&config_path);

            let app_state = AppState {
                settings: Mutex::new(initial_settings.clone()),
                config_path,
                backdrop_ctx: backdrop_ctx.clone(),
                capture_in_flight: Arc::new(AtomicBool::new(false)),
                save_debouncer: Mutex::new(None),
                capture_debouncer: Mutex::new(None),
            };
            app.manage(app_state);

            let handle_for_save = app.handle().clone();
            let save_debouncer = Debouncer::new(Duration::from_millis(400), move || {
                let state = handle_for_save.state::<AppState>();
                state.save_now();
            });

            let handle_for_capture = app.handle().clone();
            let capture_debouncer = Debouncer::new(Duration::from_millis(320), move || {
                run_linux_capture(handle_for_capture.clone());
            });

            {
                let state = app.state::<AppState>();
                *state.save_debouncer.lock().expect("save debouncer lock") = Some(save_debouncer);
                *state
                    .capture_debouncer
                    .lock()
                    .expect("capture debouncer lock") = Some(capture_debouncer);
            }

            let tray_handles = setup_tray(app.handle(), &initial_settings, handle_tray_action).ok();
            app.manage(TrayState(Mutex::new(tray_handles)));

            if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.set_min_size(Some(LogicalSize::new(
                    f64::from(MIN_WINDOW_WIDTH),
                    f64::from(MIN_WINDOW_HEIGHT),
                )));

                let b = &initial_settings.bounds;
                let _ = main_win.set_size(LogicalSize::new(f64::from(b.width), f64::from(b.height)));

                if let (Some(x), Some(y)) = (b.x, b.y) {
                    let scale = main_win.scale_factor().unwrap_or(1.0);
                    let rect = WindowRect {
                        x,
                        y,
                        width: (f64::from(b.width) * scale).round() as u32,
                        height: (f64::from(b.height) * scale).round() as u32,
                    };
                    if rect_visible_on_any_monitor(&main_win, rect) {
                        let _ = main_win.set_position(PhysicalPosition::new(x, y));
                    } else {
                        let _ = main_win.center();
                    }
                } else {
                    let _ = main_win.center();
                }

                // Show first so macOS NSWindow.windowNumber and X11 handles are assigned
                // before applying native backdrop blur effects.
                let _ = main_win.set_always_on_top(initial_settings.always_on_top);
                if initial_settings.bounds.fullscreen {
                    let _ = main_win.set_fullscreen(true);
                }
                let _ = main_win.show();
                let _ = apply_backdrop(&main_win, &initial_settings);

                let main_handle = app.handle().clone();
                let main_win_clone = main_win.clone();
                main_win.on_window_event(move |event| match event {
                    WindowEvent::Moved(pos) => {
                        let state = main_handle.state::<AppState>();
                        if state.capture_in_flight.load(Ordering::SeqCst) {
                            return;
                        }
                        let is_fs = main_win_clone.is_fullscreen().unwrap_or(false);
                        let should_capture = {
                            let mut guard = state.settings.lock().expect("settings lock");
                            if !is_fs {
                                guard.bounds.x = Some(pos.x);
                                guard.bounds.y = Some(pos.y);
                            }
                            state.should_auto_capture(&guard)
                        };
                        state.trigger_save();
                        if should_capture {
                            state.trigger_capture();
                        }
                    }
                    WindowEvent::Resized(size) => {
                        let state = main_handle.state::<AppState>();
                        if state.capture_in_flight.load(Ordering::SeqCst) {
                            return;
                        }
                        let is_fs = main_win_clone.is_fullscreen().unwrap_or(false);
                        let scale = main_win_clone.scale_factor().unwrap_or(1.0);
                        let logical_w = (f64::from(size.width) / scale)
                            .round()
                            .max(f64::from(MIN_WINDOW_WIDTH))
                            as u32;
                        let logical_h = (f64::from(size.height) / scale)
                            .round()
                            .max(f64::from(MIN_WINDOW_HEIGHT))
                            as u32;
                        let (should_capture, fs_changed) = {
                            let mut guard = state.settings.lock().expect("settings lock");
                            let changed = guard.bounds.fullscreen != is_fs;
                            guard.bounds.fullscreen = is_fs;
                            if !is_fs {
                                guard.bounds.width = logical_w;
                                guard.bounds.height = logical_h;
                            }
                            (state.should_auto_capture(&guard), changed)
                        };
                        if fs_changed {
                            emit_state(&main_handle, &state);
                        }
                        state.trigger_save();
                        if should_capture {
                            state.trigger_capture();
                        }
                    }
                    WindowEvent::CloseRequested { .. } => {
                        let state = main_handle.state::<AppState>();
                        state.save_now();
                        main_handle.exit(0);
                    }
                    _ => {}
                });

                let state = app.state::<AppState>();
                if state.should_auto_capture(&initial_settings) {
                    state.trigger_capture();
                }
            }

            if let Some(settings_win) = app.get_webview_window("settings") {
                let settings_win_clone = settings_win.clone();
                settings_win.on_window_event(move |event| match event {
                    WindowEvent::Focused(false) => {
                        let _ = settings_win_clone.hide();
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = settings_win_clone.hide();
                    }
                    _ => {}
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            update_settings,
            reset_settings,
            open_settings_popover,
            resize_settings_popover,
            close_settings_popover,
            toggle_fullscreen,
            refresh_backdrop,
            quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Frosted application");
}
