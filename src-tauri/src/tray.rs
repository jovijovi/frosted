use crate::config::{resolve_language, AppSettings, ResolvedLanguage};
use std::sync::Mutex;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

pub const MENU_TOGGLE_VISIBLE: &str = "tray_toggle_visible";
pub const MENU_OPEN_SETTINGS: &str = "tray_open_settings";
pub const MENU_ALWAYS_ON_TOP: &str = "tray_always_on_top";
pub const MENU_FULLSCREEN: &str = "tray_fullscreen";
pub const MENU_QUIT: &str = "tray_quit";

struct TrayLabels {
    toggle_visible: &'static str,
    open_settings: &'static str,
    always_on_top: &'static str,
    fullscreen: &'static str,
    quit: &'static str,
}

fn labels_for(lang: ResolvedLanguage) -> TrayLabels {
    match lang {
        ResolvedLanguage::Zh => TrayLabels {
            toggle_visible: "显示 / 隐藏磨砂窗",
            open_settings: "打开设置面板",
            always_on_top: "一直在最前",
            fullscreen: "全屏遮挡",
            quit: "退出 Frosted",
        },
        ResolvedLanguage::En => TrayLabels {
            toggle_visible: "Show / Hide Frosted",
            open_settings: "Open Settings",
            always_on_top: "Always on Top",
            fullscreen: "Fullscreen",
            quit: "Quit Frosted",
        },
    }
}

pub struct TrayHandles {
    toggle_visible: MenuItem<Wry>,
    open_settings: MenuItem<Wry>,
    always_on_top: CheckMenuItem<Wry>,
    fullscreen: CheckMenuItem<Wry>,
    quit: MenuItem<Wry>,
}

impl TrayHandles {
    pub fn sync(&self, settings: &AppSettings) {
        let labels = labels_for(resolve_language(settings.language));
        let _ = self.toggle_visible.set_text(labels.toggle_visible);
        let _ = self.open_settings.set_text(labels.open_settings);
        let _ = self.always_on_top.set_text(labels.always_on_top);
        let _ = self.always_on_top.set_checked(settings.always_on_top);
        let _ = self.fullscreen.set_text(labels.fullscreen);
        let _ = self.fullscreen.set_checked(settings.bounds.fullscreen);
        let _ = self.quit.set_text(labels.quit);
    }
}

pub struct TrayState(pub Mutex<Option<TrayHandles>>);

pub fn setup_tray<F>(
    app: &AppHandle,
    settings: &AppSettings,
    on_menu_action: F,
) -> tauri::Result<TrayHandles>
where
    F: Fn(&AppHandle, &str) + Send + Sync + 'static,
{
    let labels = labels_for(resolve_language(settings.language));

    let toggle_visible = MenuItem::with_id(app, MENU_TOGGLE_VISIBLE, labels.toggle_visible, true, None::<&str>)?;
    let open_settings = MenuItem::with_id(app, MENU_OPEN_SETTINGS, labels.open_settings, true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let always_on_top = CheckMenuItem::with_id(
        app,
        MENU_ALWAYS_ON_TOP,
        labels.always_on_top,
        true,
        settings.always_on_top,
        None::<&str>,
    )?;
    let fullscreen = CheckMenuItem::with_id(
        app,
        MENU_FULLSCREEN,
        labels.fullscreen,
        true,
        settings.bounds.fullscreen,
        None::<&str>,
    )?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, labels.quit, true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_visible,
            &open_settings,
            &sep1,
            &always_on_top,
            &fullscreen,
            &sep2,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("frosted-tray")
        .menu(&menu)
        .tooltip("Frosted")
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            on_menu_action(app, event.id().as_ref());
        })
        .on_tray_icon_event(move |tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.show();
                    let _ = main.unminimize();
                    let _ = main.set_focus();
                    crate::reapply_main_backdrop(app, &main);
                }
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;

    Ok(TrayHandles {
        toggle_visible,
        open_settings,
        always_on_top,
        fullscreen,
        quit,
    })
}
