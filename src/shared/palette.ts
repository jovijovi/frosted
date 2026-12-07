import type { AppSettings, BackdropInfo, FrostTexture } from "./types";

export interface PaletteSwatch {
  id: string;
  hex: string;
  nameZh: string;
  nameEn: string;
}

export const PRESET_SWATCHES: readonly PaletteSwatch[] = [
  { id: "ice-white", hex: "#F8FAFC", nameZh: "冰白", nameEn: "Ice White" },
  { id: "mist-grey", hex: "#CBD5E1", nameZh: "雾灰", nameEn: "Mist Grey" },
  { id: "deep-smoke", hex: "#1E293B", nameZh: "深烟", nameEn: "Deep Smoke" },
  { id: "warm-sand", hex: "#F3ECE1", nameZh: "暖米", nameEn: "Warm Sand" },
  { id: "glacier-blue", hex: "#BAE6FD", nameZh: "冰蓝", nameEn: "Glacier Blue" },
  { id: "soft-mint", hex: "#CCFBF1", nameZh: "薄荷", nameEn: "Soft Mint" },
] as const;

export interface FrostTexturePreset {
  id: FrostTexture;
  nameZh: string;
  nameEn: string;
}

export const FROST_TEXTURES: readonly FrostTexturePreset[] = [
  { id: "sandblasted", nameZh: "细砂磨砂", nameEn: "Fine Sandblast" },
  { id: "coarse_frost", nameZh: "粗砂冰雾", nameEn: "Coarse Frost" },
  { id: "reeded", nameZh: "长虹竖纹", nameEn: "Reeded Glass" },
  { id: "privacy_grid", nameZh: "方格压花", nameEn: "Privacy Grid" },
  { id: "diagonal_weave", nameZh: "斜纹压花", nameEn: "Diagonal Satin" },
  { id: "smooth", nameZh: "纯净雾面", nameEn: "Smooth Mist" },
  { id: "cathedral", nameZh: "大教堂玻璃", nameEn: "Cathedral" },
  { id: "raindrop", nameZh: "雨滴玻璃", nameEn: "Rain Glass" },
  { id: "begonia", nameZh: "海棠压花", nameEn: "Begonia Press" },
  { id: "diamond_facet", nameZh: "钻石棱镜", nameEn: "Diamond Prism" },
  { id: "ice_crackle", nameZh: "冰裂纹玻璃", nameEn: "Ice Crackle" },
  { id: "water_ripple", nameZh: "水波纹玻璃", nameEn: "Water Ripple" },
] as const;

export interface RgbColor {
  r: number;
  g: number;
  b: number;
}

export interface HslColor {
  h: number;
  s: number;
  l: number;
}

export interface GlassVisualStyle {
  tintRgba: string;
  effectiveAlpha: number;
  hazeOpacity: number;
  textureOpacity: number;
  texture: FrostTexture;
  tone: "light" | "dark";
  cornerRadiusPx: number;
  rimHighlight: string;
  rimOuter: string;
  isDarkTint: boolean;
  compositorBlurActive: boolean;
}

export function normalizeHex(input: string): string | null {
  const cleaned = input.trim().replace(/^#/, "");
  if (/^[0-9a-fA-F]{3}$/.test(cleaned)) {
    const expanded = cleaned
      .split("")
      .map((ch) => ch + ch)
      .join("")
      .toUpperCase();
    return `#${expanded}`;
  }
  if (/^[0-9a-fA-F]{6}$/.test(cleaned)) {
    return `#${cleaned.toUpperCase()}`;
  }
  return null;
}

export function hexToRgb(hex: string): RgbColor {
  const normalized = normalizeHex(hex) ?? "#F8FAFC";
  const value = normalized.slice(1);
  return {
    r: Number.parseInt(value.slice(0, 2), 16),
    g: Number.parseInt(value.slice(2, 4), 16),
    b: Number.parseInt(value.slice(4, 6), 16),
  };
}

export function rgbToHex({ r, g, b }: RgbColor): string {
  const clampByte = (n: number) =>
    Math.max(0, Math.min(255, Math.round(n)))
      .toString(16)
      .padStart(2, "0")
      .toUpperCase();
  return `#${clampByte(r)}${clampByte(g)}${clampByte(b)}`;
}

export function rgbToHsl({ r, g, b }: RgbColor): HslColor {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;
  const delta = max - min;

  if (delta === 0) {
    return { h: 0, s: 0, l: Math.round(l * 100) };
  }

  const s = delta / (1 - Math.abs(2 * l - 1));
  let h = 0;
  if (max === rn) {
    h = ((gn - bn) / delta) % 6;
  } else if (max === gn) {
    h = (bn - rn) / delta + 2;
  } else {
    h = (rn - gn) / delta + 4;
  }
  const degrees = Math.round(h * 60);
  return {
    h: degrees < 0 ? degrees + 360 : degrees,
    s: Math.round(s * 100),
    l: Math.round(l * 100),
  };
}

export function hslToHex({ h, s, l }: HslColor): string {
  const hue = ((h % 360) + 360) % 360;
  const sat = Math.max(0, Math.min(100, s)) / 100;
  const light = Math.max(0, Math.min(100, l)) / 100;

  const c = (1 - Math.abs(2 * light - 1)) * sat;
  const x = c * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = light - c / 2;

  let r1 = 0;
  let g1 = 0;
  let b1 = 0;
  if (hue < 60) {
    [r1, g1, b1] = [c, x, 0];
  } else if (hue < 120) {
    [r1, g1, b1] = [x, c, 0];
  } else if (hue < 180) {
    [r1, g1, b1] = [0, c, x];
  } else if (hue < 240) {
    [r1, g1, b1] = [0, x, c];
  } else if (hue < 300) {
    [r1, g1, b1] = [x, 0, c];
  } else {
    [r1, g1, b1] = [c, 0, x];
  }

  return rgbToHex({
    r: (r1 + m) * 255,
    g: (g1 + m) * 255,
    b: (b1 + m) * 255,
  });
}

export function relativeLuminance({ r, g, b }: RgbColor): number {
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
}

export function isDarkColorHex(hex: string): boolean {
  return relativeLuminance(hexToRgb(hex)) < 0.45;
}

/**
 * Returns true when real OS/compositor behind-window Gaussian blur is actively running
 * (native macOS/Windows/Wayland/X11 blur, or GNOME Shell extension enabled & active).
 */
export function isCompositorBlurActive(
  settings: Pick<AppSettings, "linux_blur_mode">,
  backdrop?: BackdropInfo,
): boolean {
  if (!backdrop) return false;
  if (backdrop.has_native_compositor_blur) return true;
  return (
    backdrop.supports_gnome_extension &&
    settings.linux_blur_mode === "gnome_extension" &&
    (backdrop.gnome_extension_state === "active" ||
      backdrop.gnome_extension_state === "active_needs_relogin")
  );
}

/**
 * Computes consistent visual rendering tokens for the frosted glass surface.
 *
 * When real behind-window compositor blur is active, `opacity` directly controls
 * tint translucency while `blur_strength` drives OS blur radius plus layered glass texture.
 * When running without compositor blur (e.g. Standalone mode on GNOME 45-50),
 * `blur_strength` additionally boosts optical frost diffusion and etched texture depth
 * so the glass genuinely obscures underlying desktop content across 0%..100%.
 */
export function computeGlassVisuals(
  settings: AppSettings,
  backdrop?: BackdropInfo,
): GlassVisualStyle {
  const rgb = hexToRgb(settings.tint_hex);
  const blurStrength = Math.max(0, Math.min(100, settings.blur_strength));
  const blurRatio = blurStrength / 100;
  const opacity = Math.max(0.05, Math.min(1, settings.opacity));
  const isDarkTint = relativeLuminance(rgb) < 0.45;
  const compositorBlurActive = isCompositorBlurActive(settings, backdrop);

  // Never clamp user-selected opacity downward (96-100% stays fully opaque).
  const effectiveAlpha = compositorBlurActive
    ? opacity
    : Math.max(opacity, Math.min(0.95, opacity + (1 - opacity) * blurRatio * 0.54));

  // Smooth continuous ease-out curve from 0% to 100% with no abrupt 0->1% step jump.
  const frostCurve = blurStrength === 0 ? 0 : Math.pow(blurRatio, 0.55);

  const hazeOpacity =
    Math.round(frostCurve * (compositorBlurActive ? 0.28 : 0.60) * 1000) / 1000;

  const textureOpacity =
    Math.round(frostCurve * (compositorBlurActive ? 0.74 : 0.96) * 1000) / 1000;

  const cornerRadiusPx = settings.bounds.fullscreen ? 0 : 12;

  const rimHighlight = isDarkTint
    ? "rgba(255, 255, 255, 0.22)"
    : "rgba(255, 255, 255, 0.62)";
  const rimOuter = isDarkTint
    ? "rgba(0, 0, 0, 0.42)"
    : "rgba(15, 23, 42, 0.18)";

  return {
    tintRgba: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${effectiveAlpha.toFixed(3)})`,
    effectiveAlpha: Math.round(effectiveAlpha * 1000) / 1000,
    hazeOpacity,
    textureOpacity,
    texture: settings.texture ?? "sandblasted",
    tone: isDarkTint ? "dark" : "light",
    cornerRadiusPx,
    rimHighlight,
    rimOuter,
    isDarkTint,
    compositorBlurActive,
  };
}
