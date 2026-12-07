#[cfg(target_os = "windows")]
use crate::backdrop::policy::{blur_strength_to_windows_plan, WindowsBlurMode};
#[cfg(target_os = "windows")]
use crate::config::AppSettings;
#[cfg(target_os = "windows")]
use tauri::{
    window::{Color, Effect, EffectsBuilder},
    WebviewWindow,
};

#[cfg(target_os = "windows")]
pub fn apply(window: &WebviewWindow, settings: &AppSettings) -> Result<(), String> {
    let plan =
        blur_strength_to_windows_plan(settings.blur_strength, settings.tint_rgb(), settings.opacity);

    let effect = match plan.mode {
        WindowsBlurMode::Disabled => {
            return window
                .set_effects(None)
                .map_err(|e| format!("failed to clear Windows blur: {e}"));
        }
        WindowsBlurMode::Blur => Effect::Blur,
        WindowsBlurMode::Acrylic => Effect::Acrylic,
    };

    let (r, g, b, a) = plan.rgba;
    let effects = EffectsBuilder::new()
        .effect(effect)
        .color(Color(r, g, b, a))
        .build();

    window
        .set_effects(effects)
        .map_err(|e| format!("failed to apply Windows backdrop effect: {e}"))
}
