pub mod backdrop;
pub mod config;
pub mod tray;

use crate::backdrop::{
    apply_backdrop, on_window_hidden,
    policy::{clamp_rect_in_monitor, compute_popover_position, MonitorRect, WindowRect},
    BackdropInfo, PlatformBackdropContext,
};
#[cfg(target_os = "linux")]
use crate::backdrop::policy::GnomeExtensionState;
use crate::config::{
    resolve_language, AppSettings, ResolvedLanguage, SettingsPatch, SettingsStore,
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH,
};
#[cfg(target_os = "linux")]
use crate::config::LinuxBlurMode;
use crate::tray::{
    setup_tray, TrayState, MENU_ALWAYS_ON_TOP, MENU_FULLSCREEN, MENU_OPEN_SETTINGS, MENU_QUIT,
    MENU_TOGGLE_VISIBLE,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, State,
    WebviewWindow, WindowEvent,
};

const EVENT_SETTINGS_CHANGED: &str = "frosted://settings-changed";
const POPOVER_LOGICAL_WIDTH: f64 = 296.0;
const POPOVER_LOGICAL_HEIGHT_NATIVE: f64 = 336.0;
const POPOVER_LOGICAL_HEIGHT_GNOME: f64 = 430.0;

#[derive(Debug, Clone, Serialize)]
pub struct StateSnapshot {
    pub settings: AppSettings,
    pub backdrop: BackdropInfo,
    pub effective_language: ResolvedLanguage,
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
    backdrop_ctx: Mutex<PlatformBackdropContext>,
    save_debouncer: Mutex<Option<Debouncer>>,
}

impl AppState {
    fn snapshot(&self) -> StateSnapshot {
        let settings = self.settings.lock().expect("settings lock").clone();
        let backdrop = self
            .backdrop_ctx
            .lock()
            .expect("backdrop ctx lock")
            .info
            .clone();
        let effective_language = resolve_language(settings.language);
        StateSnapshot {
            settings,
            backdrop,
            effective_language,
        }
    }

    fn backdrop_context(&self) -> PlatformBackdropContext {
        self.backdrop_ctx.lock().expect("backdrop ctx lock").clone()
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
}

pub(crate) fn reapply_main_backdrop(app: &AppHandle, main: &WebviewWindow) {
    if let Some(state) = app.try_state::<AppState>() {
        let settings = state.settings.lock().expect("settings lock").clone();
        let ctx = state.backdrop_context();
        let _ = apply_backdrop(main, &settings, &ctx);
    }
}

fn emit_state(app: &AppHandle, state: &AppState) {
    let snapshot = state.snapshot();
    if let Some(tray_state) = app.try_state::<TrayState>() {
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
    ctx: &PlatformBackdropContext,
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
    let _ = apply_backdrop(window, settings, ctx);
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

#[cfg(target_os = "linux")]
fn refresh_gnome_ext_state(state: &AppState) -> bool {
    if !state.backdrop_context().info.supports_gnome_extension {
        return false;
    }
    // Probe outside the mutex so D-Bus / subprocess I/O never blocks lock holders.
    let ext_state = crate::backdrop::gnome_ext::probe_extension_state();
    let mut ctx = state.backdrop_ctx.lock().expect("backdrop ctx lock");
    let changed = ctx.info.gnome_extension_state != ext_state;
    ctx.info.gnome_extension_state = ext_state;
    changed
}

#[cfg(not(target_os = "linux"))]
fn refresh_gnome_ext_state(_state: &AppState) -> bool {
    false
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

    let state_changed = refresh_gnome_ext_state(&state);
    let ctx = state.backdrop_context();
    if state_changed {
        let settings = state.settings.lock().expect("settings lock").clone();
        let _ = apply_backdrop(&main, &settings, &ctx);
    }

    let popover_h = if ctx.info.supports_gnome_extension {
        POPOVER_LOGICAL_HEIGHT_GNOME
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

    let ctx = state.backdrop_context();
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.set_fullscreen(next_fs);
        apply_settings_to_main_window(&main, &settings, &ctx, false);
    }

    state.save_now();
    emit_state(app, state);
    state.snapshot()
}

#[cfg(target_os = "linux")]
fn finalize_gnome_extension_change(
    app: &AppHandle,
    state: &AppState,
    ext_state: GnomeExtensionState,
    blur_mode: LinuxBlurMode,
) -> StateSnapshot {
    {
        let mut ctx = state.backdrop_ctx.lock().expect("backdrop ctx lock");
        ctx.info.gnome_extension_state = ext_state;
    }
    let next_settings = {
        let mut guard = state.settings.lock().expect("settings lock");
        guard.linux_blur_mode = blur_mode;
        guard.clone()
    };
    let ctx = state.backdrop_context();
    if let Some(main) = app.get_webview_window("main") {
        apply_settings_to_main_window(&main, &next_settings, &ctx, false);
    }
    state.save_now();
    emit_state(app, state);
    state.snapshot()
}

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
    let next_settings = {
        let mut guard = state.settings.lock().expect("settings lock");
        *guard = guard.apply_patch(patch.clone());
        guard.clone()
    };

    let ctx = state.backdrop_context();
    if let Some(main) = app.get_webview_window("main") {
        apply_settings_to_main_window(&main, &next_settings, &ctx, patch.fullscreen.is_some());
    }

    state.save_now();
    emit_state(&app, &state);
    Ok(state.snapshot())
}

#[tauri::command]
fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> StateSnapshot {
    let next_settings = {
        let mut guard = state.settings.lock().expect("settings lock");
        *guard = guard.reset_appearance_keeping_bounds();
        guard.clone()
    };

    let ctx = state.backdrop_context();
    if let Some(main) = app.get_webview_window("main") {
        apply_settings_to_main_window(&main, &next_settings, &ctx, false);
    }

    state.save_now();
    emit_state(&app, &state);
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
    let clamped_h = height.clamp(220.0, 640.0);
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
async fn install_gnome_extension(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StateSnapshot, String> {
    #[cfg(target_os = "linux")]
    {
        if !state.backdrop_context().info.supports_gnome_extension {
            return Err("GNOME companion extension is only applicable on GNOME Shell hosts".into());
        }
        let ext_state = tauri::async_runtime::spawn_blocking(
            crate::backdrop::gnome_ext::install_and_enable,
        )
        .await
        .map_err(|e| format!("extension install task failed: {e}"))??;

        Ok(finalize_gnome_extension_change(
            &app,
            &state,
            ext_state,
            LinuxBlurMode::GnomeExtension,
        ))
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, state);
        Err("GNOME companion extension is only available on Linux".into())
    }
}

#[tauri::command]
async fn uninstall_gnome_extension(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StateSnapshot, String> {
    #[cfg(target_os = "linux")]
    {
        let ext_state = tauri::async_runtime::spawn_blocking(
            crate::backdrop::gnome_ext::uninstall_and_disable,
        )
        .await
        .map_err(|e| format!("extension uninstall task failed: {e}"))??;

        Ok(finalize_gnome_extension_change(
            &app,
            &state,
            ext_state,
            LinuxBlurMode::Standalone,
        ))
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, state);
        Err("GNOME companion extension is only available on Linux".into())
    }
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
                    on_window_hidden(&main);
                    let _ = main.hide();
                    if let Some(settings_win) = app.get_webview_window("settings") {
                        let _ = settings_win.hide();
                    }
                } else {
                    let _ = main.show();
                    let _ = main.unminimize();
                    let _ = main.set_focus();
                    reapply_main_backdrop(app, &main);
                }
            }
        }
        MENU_OPEN_SETTINGS => {
            if let Some(main) = app.get_webview_window("main") {
                let was_hidden = !main.is_visible().unwrap_or(true);
                let _ = main.show();
                if was_hidden {
                    reapply_main_backdrop(app, &main);
                }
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
            let ctx = state.backdrop_context();
            if let Some(main) = app.get_webview_window("main") {
                apply_settings_to_main_window(&main, &next_settings, &ctx, false);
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

pub fn run(mut backdrop_ctx: PlatformBackdropContext) {
    tauri::Builder::default()
        .setup(move |app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let config_path = config_dir.join("settings.json");
            let initial_settings = SettingsStore::load(&config_path);

            #[cfg(target_os = "linux")]
            if backdrop_ctx.info.supports_gnome_extension
                && initial_settings.linux_blur_mode == LinuxBlurMode::GnomeExtension
                && backdrop_ctx.info.gnome_extension_state == GnomeExtensionState::InstalledDisabled
            {
                backdrop_ctx.info.gnome_extension_state =
                    crate::backdrop::gnome_ext::try_enable_if_installed_disabled();
            }

            let app_state = AppState {
                settings: Mutex::new(initial_settings.clone()),
                config_path,
                backdrop_ctx: Mutex::new(backdrop_ctx.clone()),
                save_debouncer: Mutex::new(None),
            };
            app.manage(app_state);

            let handle_for_save = app.handle().clone();
            let save_debouncer = Debouncer::new(Duration::from_millis(400), move || {
                let state = handle_for_save.state::<AppState>();
                state.save_now();
            });

            {
                let state = app.state::<AppState>();
                *state.save_debouncer.lock().expect("save debouncer lock") = Some(save_debouncer);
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

                // Show first so macOS NSWindow.windowNumber, Wayland wl_surface, and X11 XID
                // are realized before applying native compositor blur effects.
                let _ = main_win.set_always_on_top(initial_settings.always_on_top);
                if initial_settings.bounds.fullscreen {
                    let _ = main_win.set_fullscreen(true);
                }
                let _ = main_win.show();
                let _ = apply_backdrop(&main_win, &initial_settings, &backdrop_ctx);

                let main_handle = app.handle().clone();
                let main_win_clone = main_win.clone();
                main_win.on_window_event(move |event| match event {
                    WindowEvent::Moved(pos) => {
                        let state = main_handle.state::<AppState>();
                        let is_fs = main_win_clone.is_fullscreen().unwrap_or(false);
                        {
                            let mut guard = state.settings.lock().expect("settings lock");
                            if !is_fs {
                                guard.bounds.x = Some(pos.x);
                                guard.bounds.y = Some(pos.y);
                            }
                        }
                        state.trigger_save();
                    }
                    WindowEvent::Resized(size) => {
                        let state = main_handle.state::<AppState>();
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
                        let fs_changed = {
                            let mut guard = state.settings.lock().expect("settings lock");
                            let changed = guard.bounds.fullscreen != is_fs;
                            guard.bounds.fullscreen = is_fs;
                            if !is_fs {
                                guard.bounds.width = logical_w;
                                guard.bounds.height = logical_h;
                            }
                            changed
                        };
                        if fs_changed {
                            let settings = state.settings.lock().expect("settings lock").clone();
                            let ctx = state.backdrop_context();
                            let _ = apply_backdrop(&main_win_clone, &settings, &ctx);
                            emit_state(&main_handle, &state);
                        }
                        state.trigger_save();
                    }
                    WindowEvent::CloseRequested { .. } => {
                        let state = main_handle.state::<AppState>();
                        state.save_now();
                        main_handle.exit(0);
                    }
                    _ => {}
                });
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
            install_gnome_extension,
            uninstall_gnome_extension,
            quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Frosted application");
}
