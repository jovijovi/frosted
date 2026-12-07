import type { EffectiveLanguage, LanguagePref } from "./types";

export const MESSAGES = {
  zh: {
    closeSettings: "关闭设置面板",
    blurStrength: "磨砂强度",
    opacity: "透明度",
    frostTexture: "磨砂纹理",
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
    extStatusStandalone: "表面磨砂",
    extStatusActive: "60fps 已启用",
    extStatusUpdateReady: "有更新可用",
    extStatusNeedsRelogin: "需注销重登",
    extStatusDisabled: "未启用",
    extStatusNotInstalled: "未安装",
    extInstallBtn: "安装并启用 GNOME 模糊扩展",
    extUpdateBtn: "更新 GNOME 模糊扩展",
    extUninstallBtn: "卸载扩展",
    extUpdateHint:
      "检测到新版 GNOME 模糊扩展（修复遮挡窗体局部重绘残影边框），点击上方按钮更新后注销重登即可生效。",
    extUpdatedReloginHint:
      "扩展已更新至最新版本，当前仍以旧版运行；请注销并重新登录 GNOME 以激活新版残影修复。",
    extNotInstalledHint:
      "尚未安装 GNOME 扩展，当前仅显示表面磨砂纹理；点击上方按钮安装（Wayland 首次安装后需注销重登一次即可开启 60fps 真实背景模糊）。",
    extDisabledHint: "扩展已安装但尚未启用，点击上方按钮即可启用 60fps 实时背景模糊。",
    extReloginHint: "扩展已写入用户目录，请注销并重新登录 GNOME 以激活 60fps 实时模糊。",
    extStandaloneHint:
      "零扩展、零闪屏纯磨砂遮挡；拖动「磨砂强度」或切换纹理可增强遮挡效果，需要真实背景模糊时可切换至「GNOME 扩展」。",
    reset: "恢复默认",
    quit: "退出",
  },
  en: {
    closeSettings: "Close settings",
    blurStrength: "Frost Intensity",
    opacity: "Opacity",
    frostTexture: "Frost Texture",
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
    extStatusStandalone: "Surface frost",
    extStatusActive: "60fps active",
    extStatusUpdateReady: "Update available",
    extStatusNeedsRelogin: "Relogin needed",
    extStatusDisabled: "Disabled",
    extStatusNotInstalled: "Not installed",
    extInstallBtn: "Install & Enable GNOME Extension",
    extUpdateBtn: "Update GNOME Extension",
    extUninstallBtn: "Uninstall Extension",
    extUpdateHint:
      "An updated GNOME blur extension is bundled (fixes occluded-window redraw border artifacts). Click above to update, then log out and back in.",
    extUpdatedReloginHint:
      "Extension updated on disk (previous version still active in memory). Log out and back in to GNOME to activate the fix.",
    extNotInstalledHint:
      "GNOME extension is not installed yet (showing surface frost only). Click above to install; on Wayland, log out and back in once to enable 60fps background blur.",
    extDisabledHint: "Extension is installed but disabled. Click above to enable 60fps blur.",
    extReloginHint: "Extension installed. Log out and back in to GNOME to activate 60fps blur.",
    extStandaloneHint:
      "Zero-extension flash-free surface frost. Adjust Frost Intensity or Texture for stronger privacy, or switch to GNOME Ext for live 60fps blur.",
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
