import type { AppSettings } from "./types";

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
  blurPx: number;
  grainOpacity: number;
  cornerRadiusPx: number;
  rimHighlight: string;
  rimOuter: string;
  isDarkTint: boolean;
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

/**
 * Computes consistent visual rendering tokens for the frosted glass surface across
 * native OS vibrancy and Linux capture-fallback modes.
 */
export function computeGlassVisuals(
  settings: AppSettings,
  hasCapturedBackdrop: boolean,
): GlassVisualStyle {
  const rgb = hexToRgb(settings.tint_hex);
  const blurStrength = Math.max(0, Math.min(100, settings.blur_strength));
  const opacity = Math.max(0.05, Math.min(1, settings.opacity));
  const isDarkTint = relativeLuminance(rgb) < 0.45;

  // When a captured desktop bitmap is underneath on Linux fallback, scale tint alpha
  // gently so the blurred desktop remains recognizably frosted rather than washed solid.
  const effectiveAlpha = hasCapturedBackdrop
    ? Math.min(0.92, opacity * 0.68)
    : opacity;

  // Map 0..100 blur strength to 0..42px smooth Gaussian blur for fallback canvas rendering.
  const blurPx = Math.round((blurStrength / 100) * 42 * 10) / 10;

  // Subtle sandblasted glass grain scales harmoniously with blur strength.
  const grainOpacity =
    blurStrength === 0 ? 0 : Math.round((0.025 + (blurStrength / 100) * 0.105) * 1000) / 1000;

  const cornerRadiusPx = settings.bounds.fullscreen ? 0 : 12;

  const rimHighlight = isDarkTint
    ? "rgba(255, 255, 255, 0.18)"
    : "rgba(255, 255, 255, 0.52)";
  const rimOuter = isDarkTint
    ? "rgba(0, 0, 0, 0.36)"
    : "rgba(15, 23, 42, 0.16)";

  return {
    tintRgba: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${effectiveAlpha.toFixed(3)})`,
    blurPx,
    grainOpacity,
    cornerRadiusPx,
    rimHighlight,
    rimOuter,
    isDarkTint,
  };
}
