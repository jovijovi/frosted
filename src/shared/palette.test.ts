import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
  computeGlassVisuals,
  FROST_TEXTURES,
  hexToRgb,
  hslToHex,
  isCompositorBlurActive,
  normalizeHex,
  PRESET_SWATCHES,
  rgbToHsl,
} from "./palette";
import type { AppSettings, BackdropInfo } from "./types";

function makeSettings(overrides: Partial<AppSettings> = {}): AppSettings {
  return {
    blur_strength: 65,
    tint_hex: "#F8FAFC",
    opacity: 0.52,
    texture: "sandblasted",
    always_on_top: true,
    language: "auto",
    linux_blur_mode: "standalone",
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

function makeBackdrop(overrides: Partial<BackdropInfo> = {}): BackdropInfo {
  return {
    has_native_compositor_blur: false,
    supports_gnome_extension: true,
    gnome_extension_state: "not_installed",
    gnome_extension_update_available: false,
    strategy: "gnome_shell_host",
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

  it("provides 6 distinct curated preset swatches and 12 frost textures backed by light/dark CSS", () => {
    expect(PRESET_SWATCHES).toHaveLength(6);
    expect(new Set(PRESET_SWATCHES.map((s) => s.hex)).size).toBe(6);

    expect(FROST_TEXTURES).toHaveLength(12);
    expect(new Set(FROST_TEXTURES.map((t) => t.id)).size).toBe(12);

    const texturesCss = readFileSync(
      resolve(import.meta.dirname, "../styles/textures.css"),
      "utf8",
    );
    const rustConfig = readFileSync(
      resolve(import.meta.dirname, "../../src-tauri/src/config.rs"),
      "utf8",
    );
    for (const tex of FROST_TEXTURES) {
      expect(texturesCss).toMatch(new RegExp(`\\[data-texture="${tex.id}"\\]\\s*\\{`));
      expect(texturesCss).toMatch(
        new RegExp(`\\[data-texture="${tex.id}"\\]\\[data-tone="dark"\\]\\s*\\{`),
      );
      // Guard cross-language parity with Rust FrostTexture::id_str.
      expect(rustConfig).toContain(`"${tex.id}"`);
    }

    // Verify every embedded inline SVG data URI decodes cleanly with balanced <svg> tags.
    const svgMatches = [...texturesCss.matchAll(/url\("data:image\/svg\+xml,([^"]+)"\)/g)];
    expect(svgMatches).toHaveLength(24);
    for (const match of svgMatches) {
      const decoded = decodeURIComponent(match[1]);
      expect(decoded).toMatch(/^<svg\s+xmlns=['"]http:\/\/www\.w3\.org\/2000\/svg['"]/);
      expect(decoded).toMatch(/<\/svg>$/);
      expect((decoded.match(/<svg\b/g) ?? []).length).toBe(1);
      expect((decoded.match(/<\/svg>/g) ?? []).length).toBe(1);
    }
  });
});

describe("isCompositorBlurActive", () => {
  it("recognizes native compositor blur and active GNOME extension mode", () => {
    expect(
      isCompositorBlurActive(
        { linux_blur_mode: "standalone" },
        makeBackdrop({ has_native_compositor_blur: true, supports_gnome_extension: false }),
      ),
    ).toBe(true);

    expect(
      isCompositorBlurActive(
        { linux_blur_mode: "gnome_extension" },
        makeBackdrop({ gnome_extension_state: "not_installed" }),
      ),
    ).toBe(false);

    expect(
      isCompositorBlurActive(
        { linux_blur_mode: "standalone" },
        makeBackdrop({ gnome_extension_state: "active" }),
      ),
    ).toBe(false);

    expect(
      isCompositorBlurActive(
        { linux_blur_mode: "gnome_extension" },
        makeBackdrop({ gnome_extension_state: "active" }),
      ),
    ).toBe(true);

    expect(
      isCompositorBlurActive(
        { linux_blur_mode: "gnome_extension" },
        makeBackdrop({ gnome_extension_state: "active_needs_relogin" }),
      ),
    ).toBe(true);
  });
});

describe("computeGlassVisuals", () => {
  it("removes corner radius in fullscreen and disables haze/texture at zero blur", () => {
    const visuals = computeGlassVisuals(
      makeSettings({
        blur_strength: 0,
        bounds: { x: 0, y: 0, width: 1920, height: 1080, fullscreen: true },
      }),
      makeBackdrop(),
    );

    expect(visuals.cornerRadiusPx).toBe(0);
    expect(visuals.hazeOpacity).toBe(0);
    expect(visuals.textureOpacity).toBe(0);
    expect(visuals.effectiveAlpha).toBe(0.52);
  });

  it("preserves exact tint opacity when compositor blur is active and boosts frost veil when standalone", () => {
    const nativeBackdrop = makeBackdrop({
      has_native_compositor_blur: true,
      supports_gnome_extension: false,
    });
    const standaloneBackdrop = makeBackdrop({
      has_native_compositor_blur: false,
      gnome_extension_state: "not_installed",
    });

    const nativeVis = computeGlassVisuals(
      makeSettings({ blur_strength: 80, opacity: 0.5 }),
      nativeBackdrop,
    );
    const standaloneZero = computeGlassVisuals(
      makeSettings({ blur_strength: 0, opacity: 1.0 }),
      standaloneBackdrop,
    );
    const standaloneTiny = computeGlassVisuals(
      makeSettings({ blur_strength: 1, opacity: 0.5 }),
      standaloneBackdrop,
    );
    const standaloneLow = computeGlassVisuals(
      makeSettings({ blur_strength: 10, opacity: 0.5 }),
      standaloneBackdrop,
    );
    const standaloneHigh = computeGlassVisuals(
      makeSettings({ blur_strength: 100, opacity: 0.5 }),
      standaloneBackdrop,
    );

    expect(nativeVis.tintRgba).toBe("rgba(248, 250, 252, 0.500)");
    expect(nativeVis.compositorBlurActive).toBe(true);

    // Never clamp 96-100% opacity downward in standalone mode.
    expect(standaloneZero.effectiveAlpha).toBe(1);
    // Smooth 0% -> 1% ramp without abrupt pop.
    expect(standaloneTiny.textureOpacity).toBeLessThan(0.12);
    expect(standaloneTiny.hazeOpacity).toBeLessThan(0.08);

    expect(standaloneHigh.compositorBlurActive).toBe(false);
    expect(standaloneHigh.effectiveAlpha).toBeGreaterThan(standaloneLow.effectiveAlpha);
    expect(standaloneHigh.hazeOpacity).toBeGreaterThan(standaloneLow.hazeOpacity);
    expect(standaloneHigh.textureOpacity).toBeGreaterThan(standaloneLow.textureOpacity);
    expect(standaloneHigh.cornerRadiusPx).toBe(12);
  });

  it("adapts optical rim contrast and tone for dark frosted tints and preserves texture selection", () => {
    const darkVisuals = computeGlassVisuals(
      makeSettings({ tint_hex: "#1E293B", texture: "reeded" }),
    );
    const lightVisuals = computeGlassVisuals(
      makeSettings({ tint_hex: "#F8FAFC", texture: "privacy_grid" }),
    );

    expect(darkVisuals.isDarkTint).toBe(true);
    expect(darkVisuals.tone).toBe("dark");
    expect(darkVisuals.texture).toBe("reeded");

    expect(lightVisuals.isDarkTint).toBe(false);
    expect(lightVisuals.tone).toBe("light");
    expect(lightVisuals.texture).toBe("privacy_grid");
    expect(darkVisuals.rimHighlight).not.toBe(lightVisuals.rimHighlight);
  });
});
