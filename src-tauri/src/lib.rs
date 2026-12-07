pub mod backdrop;
pub mod config;
pub mod tray;

use crate::backdrop::{
    apply_backdrop,
    policy::{
        clamp_rect_in_monitor, compute_popover_position, CaptureGate, CaptureTrigger, MonitorRect,
        WindowRect, AUTO_CAPTURE_DEBOUNCE_MS,
    },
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
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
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
    boot_instant: Instant,
    capture_gate: Arc<Mutex<CaptureGate>>,
    save_debouncer: Mutex<Option<Debouncer>>,
    capture_debouncer: Mutex<Option<Debouncer>>,
}

impl AppState {
    fn now_ms(&self) -> u64 {
        self.boot_instant.elapsed().as_millis() as u64
    }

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

fn current_window_rect(window: &WebviewWindow) -> Option<WindowRect> {
    let pos = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
    Some(WindowRect {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    })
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

fn clear_captured_backdrop(app: &AppHandle, state: &AppState) {
    state
        .capture_gate
        .lock()
        .expect("capture gate")
        .clear_backdrop();
    let _ = app.emit(EVENT_BACKDROP_UPDATED, BackdropPayload { data_url: None });
}

fn maybe_schedule_auto_capture(main_win: &WebviewWindow, state: &AppState, now_ms: u64) {
    if let Some(rect) = current_window_rect(main_win) {
        let allow = state
            .capture_gate
            .lock()
            .expect("capture gate")
            .should_schedule_auto(rect, now_ms);
        if allow {
            state.trigger_capture();
        }
    }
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
        // Explicit fullscreen transitions bypass auto cooldown after a brief WM settle.
        let app_clone = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(260));
            run_linux_capture(app_clone, CaptureTrigger::Manual);
        });
    }

    state.snapshot()
}

#[cfg(target_os = "linux")]
fn run_linux_capture(app: AppHandle, trigger: CaptureTrigger) {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().expect("settings lock").clone();

    if !state.backdrop_ctx.info.supports_capture_fallback {
        return;
    }

    if settings.linux_fallback_mode == LinuxFallbackMode::FrostOnly || settings.blur_strength == 0 {
        clear_captured_backdrop(&app, &state);
        return;
    }

    let Some(main_win) = app.get_webview_window("main") else {
        return;
    };
    if !main_win.is_visible().unwrap_or(true) {
        return;
    }
    let Some(win_rect) = current_window_rect(&main_win) else {
        return;
    };
    let Some(vdesktop) = virtual_desktop_bounds(&main_win) else {
        return;
    };

    let now_ms = state.now_ms();
    let Some(token) = state
        .capture_gate
        .lock()
        .expect("capture gate")
        .try_begin(win_rect, trigger, now_ms)
    else {
        return;
    };

    let gate_arc = Arc::clone(&state.capture_gate);
    let boot_instant = state.boot_instant;
    let is_wayland = state.backdrop_ctx.is_wayland_session;
    let was_fullscreen = main_win.is_fullscreen().unwrap_or(false);
    let settings_win = app.get_webview_window("settings");
    let was_settings_visible = settings_win
        .as_ref()
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    std::thread::spawn(move || {
        struct VisibilityGuard {
            gate: Arc<Mutex<CaptureGate>>,
            token: u64,
            boot_instant: Instant,
            main: WebviewWindow,
            settings: Option<WebviewWindow>,
            restore_pos: Option<PhysicalPosition<i32>>,
            restore_settings: bool,
            captured_rect: Option<WindowRect>,
        }

        impl Drop for VisibilityGuard {
            fn drop(&mut self) {
                let _ = self.main.show();
                if let Some(pos) = self.restore_pos {
                    let _ = self.main.set_position(pos);
                }
                if self.restore_settings {
                    if let Some(ref w) = self.settings {
                        let _ = w.show();
                    }
                }
                let finished_ms = self.boot_instant.elapsed().as_millis() as u64;
                if let Ok(mut gate) = self.gate.lock() {
                    let _ = gate.finish(self.token, self.captured_rect, finished_ms);
                }
            }
        }

        let mut guard = VisibilityGuard {
            gate: Arc::clone(&gate_arc),
            token,
            boot_instant,
            main: main_win.clone(),
            settings: settings_win.clone(),
            restore_pos: if was_fullscreen {
                None
            } else {
                Some(PhysicalPosition::new(win_rect.x, win_rect.y))
            },
            restore_settings: was_settings_visible,
            captured_rect: None,
        };

        if was_settings_visible {
            if let Some(ref w) = settings_win {
                let _ = w.hide();
            }
        }
        let _ = main_win.hide();

        std::thread::sleep(Duration::from_millis(120));

        match crate::backdrop::linux::capture_window_backdrop(win_rect, vdesktop, is_wayland) {
            Ok(data_url) => {
                let still_current = gate_arc
                    .lock()
                    .map(|g| g.is_current(token))
                    .unwrap_or(false);
                if still_current {
                    guard.captured_rect = Some(win_rect);
                    let _ = app.emit(
                        EVENT_BACKDROP_UPDATED,
                        BackdropPayload {
                            data_url: Some(data_url),
                        },
                    );
                }
            }
            Err(err) => {
                let still_current = gate_arc
                    .lock()
                    .map(|g| g.is_current(token))
                    .unwrap_or(false);
                if still_current {
                    guard.captured_rect = Some(win_rect);
                    let _ = app.emit(EVENT_CAPTURE_ERROR, err);
                }
            }
        }
    });
}

#[cfg(not(target_os = "linux"))]
fn run_linux_capture(_app: AppHandle, _trigger: CaptureTrigger) {}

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
        let explicitly_selected_auto =
            patch.linux_fallback_mode == Some(LinuxFallbackMode::AutoCapture)
                && prev_mode != LinuxFallbackMode::AutoCapture
                && next_settings.blur_strength > 0;
        let woke_from_zero = prev_blur == 0 && state.should_auto_capture(&next_settings);

        if should_clear {
            clear_captured_backdrop(&app, &state);
        } else if explicitly_selected_auto || woke_from_zero {
            run_linux_capture(app.clone(), CaptureTrigger::Manual);
        }
    }

    Ok(state.snapshot())
}

#[tauri::command]
fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> StateSnapshot {
    let next_settings = {
        let mut guard = state.settings.lock().expect("settings lock");
        *guard = guard.reset_appearance_keeping_bounds();
        guard.clone()
    };

    if let Some(main) = app.get_webview_window("main") {
        apply_settings_to_main_window(&main, &next_settings, false);
    }

    state.save_now();
    emit_state(&app, &state);

    if state.backdrop_ctx.info.supports_capture_fallback
        && next_settings.linux_fallback_mode == LinuxFallbackMode::FrostOnly
    {
        clear_captured_backdrop(&app, &state);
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
fn refresh_backdrop(app: AppHandle, state: State<'_, AppState>) {
    if !state.backdrop_ctx.info.supports_capture_fallback
        || state.capture_gate.lock().expect("capture gate").is_in_flight()
    {
        return;
    }

    let switched_from_frost = {
        let mut guard = state.settings.lock().expect("settings lock");
        if guard.blur_strength == 0 {
            return;
        }
        if guard.linux_fallback_mode == LinuxFallbackMode::FrostOnly {
            guard.linux_fallback_mode = LinuxFallbackMode::ManualCapture;
            true
        } else {
            false
        }
    };

    if switched_from_frost {
        state.save_now();
        emit_state(&app, &state);
    }

    run_linux_capture(app, CaptureTrigger::Manual);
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
                boot_instant: Instant::now(),
                capture_gate: Arc::new(Mutex::new(CaptureGate::default())),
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
            let capture_debouncer =
                Debouncer::new(Duration::from_millis(AUTO_CAPTURE_DEBOUNCE_MS), move || {
                    run_linux_capture(handle_for_capture.clone(), CaptureTrigger::Auto);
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
                        let now_ms = state.now_ms();
                        if state.capture_gate.lock().expect("capture gate").is_in_flight() {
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
                            maybe_schedule_auto_capture(&main_win_clone, &state, now_ms);
                        }
                    }
                    WindowEvent::Resized(size) => {
                        let state = main_handle.state::<AppState>();
                        let now_ms = state.now_ms();
                        if state.capture_gate.lock().expect("capture gate").is_in_flight() {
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
                            maybe_schedule_auto_capture(&main_win_clone, &state, now_ms);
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
