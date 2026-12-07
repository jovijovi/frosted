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
    linuxBlurEngine: "GNOME 模糊引擎",
    modeStandalone: "纯独立模式",
    modeGnomeExtension: "GNOME 扩展",
    extStatusStandalone: "无扩展",
    extStatusActive: "60fps 已启用",
    extStatusNeedsRelogin: "需注销重登",
    extStatusDisabled: "未启用",
    extStatusNotInstalled: "未安装",
    extInstallBtn: "安装并启用 GNOME 模糊扩展",
    extUninstallBtn: "卸载扩展",
    extReloginHint: "扩展已写入用户目录，请注销并重新登录 GNOME 以激活 60fps 实时模糊。",
    extStandaloneHint: "零扩展、零闪屏纯磨砂遮挡（亦可自行搭配 Blur My Shell）。",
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
    linuxBlurEngine: "GNOME Blur Engine",
    modeStandalone: "Standalone",
    modeGnomeExtension: "GNOME Ext",
    extStatusStandalone: "No extension",
    extStatusActive: "60fps active",
    extStatusNeedsRelogin: "Relogin needed",
    extStatusDisabled: "Disabled",
    extStatusNotInstalled: "Not installed",
    extInstallBtn: "Install & Enable GNOME Extension",
    extUninstallBtn: "Uninstall Extension",
    extReloginHint: "Extension installed. Log out and back in to GNOME to activate 60fps blur.",
    extStandaloneHint: "Zero-extension flash-free frost (also works with Blur My Shell).",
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
