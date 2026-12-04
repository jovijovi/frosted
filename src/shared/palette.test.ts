import { describe, expect, it } from "vitest";
import {
  computeGlassVisuals,
  hexToRgb,
  hslToHex,
  normalizeHex,
  PRESET_SWATCHES,
  rgbToHsl,
} from "./palette";
import type { AppSettings } from "./types";

function makeSettings(overrides: Partial<AppSettings> = {}): AppSettings {
  return {
    blur_strength: 65,
    tint_hex: "#F8FAFC",
    opacity: 0.52,
    always_on_top: true,
    language: "auto",
    linux_fallback_mode: "auto_capture",
    bounds: {
      x: 100,
      y: 100,
      width: 420,
      height: 300,
      fullscreen: false,
    },
    ...overrides,
  };
}

describe("palette color normalization and conversions", () => {
  it("normalizes 3-digit and 6-digit hex strings and rejects invalid inputs", () => {
    expect(normalizeHex(" #0af ")).toBe("#00AAFF");
    expect(normalizeHex("1e293b")).toBe("#1E293B");
    expect(normalizeHex("#12345")).toBeNull();
    expect(normalizeHex("xyz")).toBeNull();
  });

  it("round-trips representative RGB and HSL values accurately", () => {
    const glacier = hexToRgb("#BAE6FD");
    expect(glacier).toEqual({ r: 186, g: 230, b: 253 });

    const hsl = rgbToHsl(glacier);
    const back = hslToHex(hsl);
    expect(back).toMatch(/^#[0-9A-F]{6}$/);
    const rgbBack = hexToRgb(back);
    expect(Math.abs(rgbBack.r - glacier.r)).toBeLessThanOrEqual(4);
    expect(Math.abs(rgbBack.g - glacier.g)).toBeLessThanOrEqual(4);
    expect(Math.abs(rgbBack.b - glacier.b)).toBeLessThanOrEqual(4);
  });

  it("provides 6 distinct curated preset swatches", () => {
    expect(PRESET_SWATCHES).toHaveLength(6);
    const uniqueHex = new Set(PRESET_SWATCHES.map((s) => s.hex));
    expect(uniqueHex.size).toBe(6);
  });
});

describe("computeGlassVisuals", () => {
  it("removes corner radius in fullscreen and disables grain at zero blur", () => {
    const visuals = computeGlassVisuals(
      makeSettings({
        blur_strength: 0,
        bounds: { x: 0, y: 0, width: 1920, height: 1080, fullscreen: true },
      }),
      false,
    );

    expect(visuals.cornerRadiusPx).toBe(0);
    expect(visuals.blurPx).toBe(0);
    expect(visuals.grainOpacity).toBe(0);
  });

  it("scales tint opacity gently when Linux captured backdrop is active", () => {
    const nativeVisuals = computeGlassVisuals(makeSettings({ opacity: 0.6 }), false);
    const fallbackVisuals = computeGlassVisuals(makeSettings({ opacity: 0.6 }), true);

    expect(nativeVisuals.tintRgba).toBe("rgba(248, 250, 252, 0.600)");
    expect(fallbackVisuals.tintRgba).toBe("rgba(248, 250, 252, 0.408)");
    expect(fallbackVisuals.blurPx).toBeGreaterThan(20);
    expect(fallbackVisuals.grainOpacity).toBeGreaterThan(0);
  });

  it("adapts optical rim contrast for dark frosted tints", () => {
    const darkVisuals = computeGlassVisuals(makeSettings({ tint_hex: "#1E293B" }), false);
    const lightVisuals = computeGlassVisuals(makeSettings({ tint_hex: "#F8FAFC" }), false);

    expect(darkVisuals.isDarkTint).toBe(true);
    expect(lightVisuals.isDarkTint).toBe(false);
    expect(darkVisuals.rimHighlight).not.toBe(lightVisuals.rimHighlight);
  });
});
