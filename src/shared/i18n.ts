import type { EffectiveLanguage, LanguagePref } from "./types";

export const MESSAGES = {
  zh: {
    blurStrength: "磨砂强度",
    opacity: "透明度",
    palette: "磨砂调色盘",
    customColor: "自定义颜色",
    hue: "色相",
    saturation: "饱和度",
    lightness: "明度",
    alwaysOnTop: "一直在最前",
    fullscreen: "全屏",
    exitFullscreen: "退出全屏",
    refreshBackdrop: "刷新底层模糊",
    modeAutoCapture: "自动抓取",
    modeManualCapture: "手动刷新",
    modeFrostOnly: "纯磨砂",
    backendFallback: "截屏模糊降级",
    backendNative: "系统原生模糊",
    captureDenied: "截屏未授权，已保持纯磨砂",
    reset: "恢复默认",
    quit: "退出",
  },
  en: {
    blurStrength: "Blur Intensity",
    opacity: "Opacity",
    palette: "Frost Palette",
    customColor: "Custom Color",
    hue: "Hue",
    saturation: "Saturation",
    lightness: "Lightness",
    alwaysOnTop: "Always on Top",
    fullscreen: "Fullscreen",
    exitFullscreen: "Exit Fullscreen",
    refreshBackdrop: "Refresh Backdrop",
    modeAutoCapture: "Auto",
    modeManualCapture: "Manual",
    modeFrostOnly: "Frost Only",
    backendFallback: "Capture Fallback",
    backendNative: "Native Blur",
    captureDenied: "Capture denied — frost layer active",
    reset: "Reset",
    quit: "Quit",
  },
} as const;

export type MessageKey = keyof typeof MESSAGES.en;

export function resolveUiLanguage(
  pref: LanguagePref,
  fallbackLocale: string,
): EffectiveLanguage {
  if (pref === "zh") return "zh";
  if (pref === "en") return "en";
  return fallbackLocale.toLowerCase().startsWith("zh") ? "zh" : "en";
}

export function t(lang: EffectiveLanguage, key: MessageKey): string {
  return MESSAGES[lang][key];
}
