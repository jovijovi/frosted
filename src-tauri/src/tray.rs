use crate::config::{resolve_language, AppSettings, FrostTexture, ResolvedLanguage};
use std::sync::Mutex;
use tauri::{
    menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    AppHandle, Wry,
};

const MENU_TOGGLE_VISIBLE: &str = "tray_toggle_visible";
const MENU_OPEN_SETTINGS: &str = "tray_open_settings";
const MENU_ALWAYS_ON_TOP: &str = "tray_always_on_top";
const MENU_FULLSCREEN: &str = "tray_fullscreen";
const MENU_RESET: &str = "tray_reset";
const MENU_QUIT: &str = "tray_quit";

const TEXTURE_PREFIX: &str = "tray_texture_";
const PALETTE_PREFIX: &str = "tray_palette_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleVisible,
    OpenSettings,
    SetTexture(FrostTexture),
    SetPalette(&'static str),
    ToggleAlwaysOnTop,
    ToggleFullscreen,
    ResetAppearance,
    Quit,
}

struct TextureTrayMeta {
    texture: FrostTexture,
    id_suffix: &'static str,
    zh: &'static str,
    en: &'static str,
}

const TEXTURE_TRAY_META: &[TextureTrayMeta] = &[
    TextureTrayMeta {
        texture: FrostTexture::Sandblasted,
        id_suffix: "sandblasted",
        zh: "细砂磨砂",
        en: "Fine Sandblast",
    },
    TextureTrayMeta {
        texture: FrostTexture::CoarseFrost,
        id_suffix: "coarse_frost",
        zh: "粗砂冰雾",
        en: "Coarse Frost",
    },
    TextureTrayMeta {
        texture: FrostTexture::Reeded,
        id_suffix: "reeded",
        zh: "长虹竖纹",
        en: "Reeded Glass",
    },
    TextureTrayMeta {
        texture: FrostTexture::PrivacyGrid,
        id_suffix: "privacy_grid",
        zh: "方格压花",
        en: "Privacy Grid",
    },
    TextureTrayMeta {
        texture: FrostTexture::DiagonalWeave,
        id_suffix: "diagonal_weave",
        zh: "斜纹压花",
        en: "Diagonal Satin",
    },
    TextureTrayMeta {
        texture: FrostTexture::Smooth,
        id_suffix: "smooth",
        zh: "纯净雾面",
        en: "Smooth Mist",
    },
];

pub struct PaletteTrayPreset {
    pub id_suffix: &'static str,
    pub hex: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
}

pub const PALETTE_TRAY_PRESETS: &[PaletteTrayPreset] = &[
    PaletteTrayPreset {
        id_suffix: "ice_white",
        hex: "#F8FAFC",
        zh: "冰白",
        en: "Ice White",
    },
    PaletteTrayPreset {
        id_suffix: "mist_grey",
        hex: "#CBD5E1",
        zh: "雾灰",
        en: "Mist Grey",
    },
    PaletteTrayPreset {
        id_suffix: "deep_smoke",
        hex: "#1E293B",
        zh: "深烟",
        en: "Deep Smoke",
    },
    PaletteTrayPreset {
        id_suffix: "warm_sand",
        hex: "#F3ECE1",
        zh: "暖米",
        en: "Warm Sand",
    },
    PaletteTrayPreset {
        id_suffix: "glacier_blue",
        hex: "#BAE6FD",
        zh: "冰蓝",
        en: "Glacier Blue",
    },
    PaletteTrayPreset {
        id_suffix: "soft_mint",
        hex: "#CCFBF1",
        zh: "薄荷",
        en: "Soft Mint",
    },
];

pub fn parse_tray_action(id: &str) -> Option<TrayAction> {
    match id {
        MENU_TOGGLE_VISIBLE => Some(TrayAction::ToggleVisible),
        MENU_OPEN_SETTINGS => Some(TrayAction::OpenSettings),
        MENU_ALWAYS_ON_TOP => Some(TrayAction::ToggleAlwaysOnTop),
        MENU_FULLSCREEN => Some(TrayAction::ToggleFullscreen),
        MENU_RESET => Some(TrayAction::ResetAppearance),
        MENU_QUIT => Some(TrayAction::Quit),
        _ => {
            if let Some(suffix) = id.strip_prefix(TEXTURE_PREFIX) {
                return TEXTURE_TRAY_META
                    .iter()
                    .find(|m| m.id_suffix == suffix)
                    .map(|m| TrayAction::SetTexture(m.texture));
            }
            if let Some(suffix) = id.strip_prefix(PALETTE_PREFIX) {
                return PALETTE_TRAY_PRESETS
                    .iter()
                    .find(|p| p.id_suffix == suffix)
                    .map(|p| TrayAction::SetPalette(p.hex));
            }
            None
        }
    }
}

struct TrayLabels {
    toggle_visible: &'static str,
    open_settings: &'static str,
    texture_menu: &'static str,
    palette_menu: &'static str,
    always_on_top: &'static str,
    fullscreen: &'static str,
    reset: &'static str,
    quit: &'static str,
}

fn labels_for(lang: ResolvedLanguage) -> TrayLabels {
    match lang {
        ResolvedLanguage::Zh => TrayLabels {
            toggle_visible: "显示 / 隐藏磨砂窗",
            open_settings: "打开设置面板…",
            texture_menu: "磨砂纹理",
            palette_menu: "磨砂调色盘",
            always_on_top: "一直在最前",
            fullscreen: "全屏遮挡",
            reset: "恢复默认外观",
            quit: "退出 Frosted",
        },
        ResolvedLanguage::En => TrayLabels {
            toggle_visible: "Show / Hide Frosted",
            open_settings: "Open Settings…",
            texture_menu: "Frost Texture",
            palette_menu: "Frost Palette",
            always_on_top: "Always on Top",
            fullscreen: "Fullscreen",
            reset: "Reset Appearance",
            quit: "Quit Frosted",
        },
    }
}

pub struct TrayHandles {
    toggle_visible: MenuItem<Wry>,
    open_settings: MenuItem<Wry>,
    texture_submenu: Submenu<Wry>,
    texture_items: Vec<(&'static TextureTrayMeta, CheckMenuItem<Wry>)>,
    palette_submenu: Submenu<Wry>,
    palette_items: Vec<(&'static PaletteTrayPreset, CheckMenuItem<Wry>)>,
    always_on_top: CheckMenuItem<Wry>,
    fullscreen: CheckMenuItem<Wry>,
    reset: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

impl TrayHandles {
    pub fn sync(&self, settings: &AppSettings) {
        let lang = resolve_language(settings.language);
        let labels = labels_for(lang);
        let _ = self.toggle_visible.set_text(labels.toggle_visible);
        let _ = self.open_settings.set_text(labels.open_settings);
        let _ = self.texture_submenu.set_text(labels.texture_menu);
        for (meta, item) in &self.texture_items {
            let label = match lang {
                ResolvedLanguage::Zh => meta.zh,
                ResolvedLanguage::En => meta.en,
            };
            let _ = item.set_text(label);
            let _ = item.set_checked(settings.texture == meta.texture);
        }
        let _ = self.palette_submenu.set_text(labels.palette_menu);
        for (preset, item) in &self.palette_items {
            let label = match lang {
                ResolvedLanguage::Zh => preset.zh,
                ResolvedLanguage::En => preset.en,
            };
            let _ = item.set_text(label);
            let _ = item.set_checked(settings.tint_hex.eq_ignore_ascii_case(preset.hex));
        }
        let _ = self.always_on_top.set_text(labels.always_on_top);
        let _ = self.always_on_top.set_checked(settings.always_on_top);
        let _ = self.fullscreen.set_text(labels.fullscreen);
        let _ = self.fullscreen.set_checked(settings.bounds.fullscreen);
        let _ = self.reset.set_text(labels.reset);
        let _ = self.quit.set_text(labels.quit);
    }
}

pub struct TrayState(pub Mutex<Option<TrayHandles>>);

pub fn setup_tray<F>(
    app: &AppHandle,
    settings: &AppSettings,
    on_action: F,
) -> tauri::Result<TrayHandles>
where
    F: Fn(&AppHandle, TrayAction) + Send + Sync + 'static,
{
    let lang = resolve_language(settings.language);
    let labels = labels_for(lang);

    let toggle_visible =
        MenuItem::with_id(app, MENU_TOGGLE_VISIBLE, labels.toggle_visible, true, None::<&str>)?;
    let open_settings =
        MenuItem::with_id(app, MENU_OPEN_SETTINGS, labels.open_settings, true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;

    let mut texture_items = Vec::with_capacity(TEXTURE_TRAY_META.len());
    for meta in TEXTURE_TRAY_META {
        let id = format!("{TEXTURE_PREFIX}{}", meta.id_suffix);
        let label = match lang {
            ResolvedLanguage::Zh => meta.zh,
            ResolvedLanguage::En => meta.en,
        };
        let item = CheckMenuItem::with_id(
            app,
            id,
            label,
            true,
            settings.texture == meta.texture,
            None::<&str>,
        )?;
        texture_items.push((meta, item));
    }
    let texture_refs: Vec<&dyn IsMenuItem<Wry>> = texture_items
        .iter()
        .map(|(_, item)| item as &dyn IsMenuItem<Wry>)
        .collect();
    let texture_submenu = Submenu::with_items(app, labels.texture_menu, true, &texture_refs)?;

    let mut palette_items = Vec::with_capacity(PALETTE_TRAY_PRESETS.len());
    for preset in PALETTE_TRAY_PRESETS {
        let id = format!("{PALETTE_PREFIX}{}", preset.id_suffix);
        let label = match lang {
            ResolvedLanguage::Zh => preset.zh,
            ResolvedLanguage::En => preset.en,
        };
        let checked = settings.tint_hex.eq_ignore_ascii_case(preset.hex);
        let item = CheckMenuItem::with_id(app, id, label, true, checked, None::<&str>)?;
        palette_items.push((preset, item));
    }
    let palette_refs: Vec<&dyn IsMenuItem<Wry>> = palette_items
        .iter()
        .map(|(_, item)| item as &dyn IsMenuItem<Wry>)
        .collect();
    let palette_submenu = Submenu::with_items(app, labels.palette_menu, true, &palette_refs)?;

    let sep2 = PredefinedMenuItem::separator(app)?;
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
    let reset = MenuItem::with_id(app, MENU_RESET, labels.reset, true, None::<&str>)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, labels.quit, true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_visible,
            &open_settings,
            &sep1,
            &texture_submenu,
            &palette_submenu,
            &sep2,
            &always_on_top,
            &fullscreen,
            &reset,
            &sep3,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("frosted-tray")
        .menu(&menu)
        .tooltip("Frosted")
        .show_menu_on_left_click(true)
        .on_menu_event(move |app, event| {
            if let Some(action) = parse_tray_action(event.id().as_ref()) {
                on_action(app, action);
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;

    Ok(TrayHandles {
        toggle_visible,
        open_settings,
        texture_submenu,
        texture_items,
        palette_submenu,
        palette_items,
        always_on_top,
        fullscreen,
        reset,
        quit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typed_tray_actions_for_all_textures_and_palettes() {
        assert_eq!(
            parse_tray_action(MENU_TOGGLE_VISIBLE),
            Some(TrayAction::ToggleVisible)
        );
        assert_eq!(
            parse_tray_action(MENU_OPEN_SETTINGS),
            Some(TrayAction::OpenSettings)
        );
        assert_eq!(parse_tray_action(MENU_RESET), Some(TrayAction::ResetAppearance));
        assert_eq!(parse_tray_action(MENU_QUIT), Some(TrayAction::Quit));

        assert_eq!(TEXTURE_TRAY_META.len(), FrostTexture::ALL.len());
        for meta in TEXTURE_TRAY_META {
            let id = format!("{TEXTURE_PREFIX}{}", meta.id_suffix);
            assert_eq!(parse_tray_action(&id), Some(TrayAction::SetTexture(meta.texture)));
        }
        assert_eq!(parse_tray_action("tray_texture_unknown"), None);

        for preset in PALETTE_TRAY_PRESETS {
            let id = format!("{PALETTE_PREFIX}{}", preset.id_suffix);
            assert_eq!(parse_tray_action(&id), Some(TrayAction::SetPalette(preset.hex)));
        }
        assert_eq!(parse_tray_action("tray_palette_unknown"), None);
    }
}
