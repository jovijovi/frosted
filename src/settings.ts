import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { resolveUiLanguage, t, type MessageKey } from "./shared/i18n";
import {
  FROST_TEXTURES,
  hexToRgb,
  hslToHex,
  isDarkColorHex,
  normalizeHex,
  PRESET_SWATCHES,
  rgbToHsl,
} from "./shared/palette";
import type {
  EffectiveLanguage,
  FrostTexture,
  LinuxBlurMode,
  SettingsPatch,
  StateSnapshot,
} from "./shared/types";

const panelEl = document.getElementById("settings-panel") as HTMLElement;
const headerEl = document.getElementById("panel-header") as HTMLElement;
const closeBtn = document.getElementById("btn-close") as HTMLButtonElement;
const blurRange = document.getElementById("blur-range") as HTMLInputElement;
const blurValue = document.getElementById("blur-value") as HTMLOutputElement;
const opacityRange = document.getElementById("opacity-range") as HTMLInputElement;
const opacityValue = document.getElementById("opacity-value") as HTMLOutputElement;
const textureGrid = document.getElementById("texture-grid") as HTMLElement;
const textureNameReadout = document.getElementById("texture-name-readout") as HTMLElement;
const tintHexReadout = document.getElementById("tint-hex-readout") as HTMLElement;
const swatchesContainer = document.getElementById("palette-swatches") as HTMLElement;
const customColorToggle = document.getElementById("custom-color-toggle") as HTMLButtonElement;
const customColorPreview = document.getElementById("custom-color-preview") as HTMLElement;
const customDrawer = document.getElementById("custom-color-drawer") as HTMLElement;
const hueRange = document.getElementById("hue-range") as HTMLInputElement;
const saturationRange = document.getElementById("saturation-range") as HTMLInputElement;
const lightnessRange = document.getElementById("lightness-range") as HTMLInputElement;
const hexInput = document.getElementById("hex-input") as HTMLInputElement;
const toggleOnTopBtn = document.getElementById("toggle-ontop") as HTMLButtonElement;
const toggleFullscreenBtn = document.getElementById("toggle-fullscreen") as HTMLButtonElement;
const fullscreenLabelEl = document.getElementById("fullscreen-label") as HTMLElement;
const gnomeBlurSection = document.getElementById("gnome-blur-section") as HTMLElement;
const extStatusDot = document.getElementById("ext-status-dot") as HTMLElement;
const extStatusText = document.getElementById("ext-status-text") as HTMLElement;
const modeButtons = document.querySelectorAll<HTMLButtonElement>(".mode-btn");
const extActionsEl = document.getElementById("ext-actions") as HTMLElement;
const installExtBtn = document.getElementById("btn-install-ext") as HTMLButtonElement;
const uninstallExtBtn = document.getElementById("btn-uninstall-ext") as HTMLButtonElement;
const extNoticeEl = document.getElementById("ext-notice") as HTMLElement;
const resetBtn = document.getElementById("btn-reset") as HTMLButtonElement;
const quitBtn = document.getElementById("btn-quit") as HTMLButtonElement;
const langButtons = document.querySelectorAll<HTMLButtonElement>(".lang-btn");

let currentState: StateSnapshot | null = null;
let pendingPatch: SettingsPatch | null = null;
let patchFrame: number | null = null;
let customHue = 210;
let customSat = 40;
let customLightness = 92;

function setSliderFill(input: HTMLInputElement): void {
  const min = Number(input.min);
  const max = Number(input.max);
  const val = Number(input.value);
  const pct = max > min ? ((val - min) / (max - min)) * 100 : 0;
  input.style.background = `linear-gradient(90deg, var(--accent) 0%, var(--accent) ${pct}%, rgba(148, 163, 184, 0.24) ${pct}%, rgba(148, 163, 184, 0.24) 100%)`;
}

function fitWindowHeight(): void {
  window.requestAnimationFrame(() => {
    const height = Math.ceil(panelEl.scrollHeight);
    if (height >= 240) {
      void invoke("resize_settings_window", { height });
    }
  });
}

function queuePatch(patch: SettingsPatch): void {
  pendingPatch = { ...(pendingPatch ?? {}), ...patch };
  if (patchFrame !== null) return;
  patchFrame = window.requestAnimationFrame(() => {
    const toSend = pendingPatch;
    pendingPatch = null;
    patchFrame = null;
    if (toSend) {
      void invoke("update_settings", { patch: toSend });
    }
  });
}

function textureDisplayName(texture: FrostTexture, lang: EffectiveLanguage): string {
  const preset = FROST_TEXTURES.find((item) => item.id === texture) ?? FROST_TEXTURES[0];
  return lang === "zh" ? preset.nameZh : preset.nameEn;
}

function applyTranslations(lang: EffectiveLanguage, snapshot: StateSnapshot): void {
  document.documentElement.lang = lang;

  const nodes = document.querySelectorAll<HTMLElement>("[data-i18n]");
  nodes.forEach((node) => {
    const key = node.dataset.i18n as MessageKey | undefined;
    if (key) {
      node.textContent = t(lang, key);
    }
  });

  const closeLabel = t(lang, "closeSettings");
  closeBtn.title = closeLabel;
  closeBtn.setAttribute("aria-label", closeLabel);

  fullscreenLabelEl.textContent = snapshot.settings.bounds.fullscreen
    ? t(lang, "exitFullscreen")
    : t(lang, "fullscreen");

  customColorToggle.title = t(lang, "customColor");

  langButtons.forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.lang === lang);
  });

  const swatches = swatchesContainer.querySelectorAll<HTMLButtonElement>(".swatch");
  swatches.forEach((swatch) => {
    const preset = PRESET_SWATCHES.find((p) => p.hex === swatch.dataset.hex);
    if (preset) {
      swatch.title = lang === "zh" ? preset.nameZh : preset.nameEn;
      swatch.setAttribute("aria-label", swatch.title);
    }
  });

  textureGrid.setAttribute("aria-label", t(lang, "frostTexture"));
  swatchesContainer.setAttribute("aria-label", t(lang, "palette"));

  const textureCards = textureGrid.querySelectorAll<HTMLButtonElement>(".texture-card");
  textureCards.forEach((card) => {
    const id = card.dataset.texture as FrostTexture | undefined;
    if (!id) return;
    const label = textureDisplayName(id, lang);
    const labelEl = card.querySelector<HTMLElement>(".texture-card-label");
    if (labelEl) {
      labelEl.textContent = label;
    }
    card.setAttribute("aria-label", label);
  });

  textureNameReadout.textContent = textureDisplayName(snapshot.settings.texture, lang);
}

function updateColorReadout(hex: string): void {
  tintHexReadout.textContent = hex;
  customColorPreview.style.background = hex;

  const rgb = hexToRgb(hex);
  const tone = isDarkColorHex(hex) ? "dark" : "light";
  const tintOverlay = `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.72)`;

  textureGrid.querySelectorAll<HTMLElement>(".texture-swatch-tint").forEach((el) => {
    el.style.backgroundColor = tintOverlay;
  });
  textureGrid.querySelectorAll<HTMLElement>(".frost-texture-layer").forEach((el) => {
    el.dataset.tone = tone;
  });
}

function syncTextureSelection(texture: FrostTexture, lang: EffectiveLanguage): void {
  textureNameReadout.textContent = textureDisplayName(texture, lang);
  textureGrid.querySelectorAll<HTMLButtonElement>(".texture-card").forEach((card) => {
    card.setAttribute("aria-checked", String(card.dataset.texture === texture));
  });
}

function syncColorControls(hex: string): void {
  updateColorReadout(hex);

  const swatches = swatchesContainer.querySelectorAll<HTMLButtonElement>(".swatch");
  swatches.forEach((swatch) => {
    const isMatch = swatch.dataset.hex?.toUpperCase() === hex.toUpperCase();
    swatch.setAttribute("aria-checked", String(isMatch));
  });

  if (document.activeElement !== hexInput) {
    hexInput.value = hex;
  }

  const hsl = rgbToHsl(hexToRgb(hex));
  if (hsl.s > 0) {
    customHue = hsl.h;
  }
  customSat = hsl.s;
  customLightness = Math.max(8, Math.min(98, hsl.l));
  hueRange.value = String(customHue);
  saturationRange.value = String(customSat);
  lightnessRange.value = String(customLightness);
  setSliderFill(saturationRange);
  setSliderFill(lightnessRange);
}

function renderGnomeSection(snapshot: StateSnapshot, lang: EffectiveLanguage): void {
  const { settings, backdrop } = snapshot;
  gnomeBlurSection.hidden = !backdrop.supports_gnome_extension;
  if (!backdrop.supports_gnome_extension) {
    return;
  }

  modeButtons.forEach((btn) => {
    btn.setAttribute("aria-checked", String(btn.dataset.mode === settings.linux_blur_mode));
  });

  const extState = backdrop.gnome_extension_state;
  const isStandalone = settings.linux_blur_mode === "standalone";

  extStatusDot.className = "status-dot";
  if (isStandalone) {
    extStatusDot.classList.add("dot-neutral");
    extStatusText.textContent = t(lang, "extStatusStandalone");
    extActionsEl.hidden = extState === "not_installed";
    installExtBtn.hidden = true;
    uninstallExtBtn.hidden = extState === "not_installed";
    extNoticeEl.textContent = t(lang, "extStandaloneHint");
    extNoticeEl.className = "hint-note";
    extNoticeEl.hidden = false;
    return;
  }

  extActionsEl.hidden = false;
  installExtBtn.textContent = backdrop.gnome_extension_update_available
    ? t(lang, "extUpdateBtn")
    : t(lang, "extInstallBtn");

  if (extState === "active") {
    if (backdrop.gnome_extension_update_available) {
      extStatusDot.classList.add("dot-warn");
      extStatusText.textContent = t(lang, "extStatusUpdateReady");
      installExtBtn.hidden = false;
      uninstallExtBtn.hidden = false;
      extNoticeEl.textContent = t(lang, "extUpdateHint");
      extNoticeEl.className = "status-notice";
      extNoticeEl.hidden = false;
    } else {
      extStatusDot.classList.add("dot-active");
      extStatusText.textContent = t(lang, "extStatusActive");
      installExtBtn.hidden = true;
      uninstallExtBtn.hidden = false;
      extNoticeEl.hidden = true;
    }
  } else if (extState === "active_needs_relogin") {
    extStatusDot.classList.add("dot-warn");
    extStatusText.textContent = t(lang, "extStatusNeedsRelogin");
    installExtBtn.hidden = true;
    uninstallExtBtn.hidden = false;
    extNoticeEl.textContent = t(lang, "extUpdatedReloginHint");
    extNoticeEl.className = "status-notice";
    extNoticeEl.hidden = false;
  } else if (extState === "installed_needs_relogin") {
    extStatusDot.classList.add("dot-warn");
    extStatusText.textContent = t(lang, "extStatusNeedsRelogin");
    installExtBtn.hidden = !backdrop.gnome_extension_update_available;
    uninstallExtBtn.hidden = false;
    extNoticeEl.textContent = backdrop.gnome_extension_update_available
      ? t(lang, "extUpdateHint")
      : t(lang, "extReloginHint");
    extNoticeEl.className = "status-notice";
    extNoticeEl.hidden = false;
  } else if (extState === "installed_disabled") {
    extStatusDot.classList.add("dot-warn");
    extStatusText.textContent = t(lang, "extStatusDisabled");
    installExtBtn.hidden = false;
    uninstallExtBtn.hidden = false;
    extNoticeEl.textContent = backdrop.gnome_extension_update_available
      ? t(lang, "extUpdateHint")
      : t(lang, "extDisabledHint");
    extNoticeEl.className = "status-notice";
    extNoticeEl.hidden = false;
  } else {
    extStatusDot.classList.add("dot-warn");
    extStatusText.textContent = t(lang, "extStatusNotInstalled");
    installExtBtn.hidden = false;
    uninstallExtBtn.hidden = true;
    extNoticeEl.textContent = t(lang, "extNotInstalledHint");
    extNoticeEl.className = "status-notice";
    extNoticeEl.hidden = false;
  }
}

function renderState(snapshot: StateSnapshot): void {
  currentState = snapshot;
  const { settings } = snapshot;

  const lang = resolveUiLanguage(settings.language, snapshot.effective_language);
  applyTranslations(lang, snapshot);

  blurRange.value = String(settings.blur_strength);
  blurValue.textContent = `${settings.blur_strength}%`;
  setSliderFill(blurRange);

  const opacityPct = Math.round(settings.opacity * 100);
  opacityRange.value = String(opacityPct);
  opacityValue.textContent = `${opacityPct}%`;
  setSliderFill(opacityRange);

  syncTextureSelection(settings.texture, lang);
  syncColorControls(settings.tint_hex);

  toggleOnTopBtn.setAttribute("aria-pressed", String(settings.always_on_top));
  toggleFullscreenBtn.setAttribute("aria-pressed", String(settings.bounds.fullscreen));

  renderGnomeSection(snapshot, lang);
  fitWindowHeight();
}

function bindRadioGroupKeyboardNav(container: HTMLElement, itemSelector: string): void {
  container.addEventListener("keydown", (event: KeyboardEvent) => {
    const step =
      event.key === "ArrowRight" || event.key === "ArrowDown"
        ? 1
        : event.key === "ArrowLeft" || event.key === "ArrowUp"
          ? -1
          : 0;
    if (step === 0) return;

    const items = Array.from(container.querySelectorAll<HTMLButtonElement>(itemSelector));
    if (items.length === 0) return;
    const currentIndex = items.indexOf(document.activeElement as HTMLButtonElement);
    if (currentIndex < 0) return;

    event.preventDefault();
    const nextItem = items[(currentIndex + step + items.length) % items.length];
    nextItem.focus();
    nextItem.click();
  });
}

function buildTextureCards(): void {
  textureGrid.innerHTML = "";
  FROST_TEXTURES.forEach((preset) => {
    const card = document.createElement("button");
    card.type = "button";
    card.className = "texture-card";
    card.setAttribute("role", "radio");
    card.dataset.texture = preset.id;
    card.setAttribute("aria-checked", "false");

    const specimen = document.createElement("span");
    specimen.className = "texture-specimen";
    specimen.setAttribute("aria-hidden", "true");

    const tint = document.createElement("span");
    tint.className = "texture-swatch-tint";

    const texLayer = document.createElement("span");
    texLayer.className = "texture-swatch-pattern frost-texture-layer";
    texLayer.dataset.texture = preset.id;
    texLayer.dataset.tone = "light";

    specimen.append(tint, texLayer);

    const label = document.createElement("span");
    label.className = "texture-card-label";
    label.textContent = preset.nameEn;

    card.append(specimen, label);
    card.addEventListener("click", () => {
      const lang = currentState
        ? resolveUiLanguage(currentState.settings.language, currentState.effective_language)
        : "en";
      syncTextureSelection(preset.id, lang);
      queuePatch({ texture: preset.id });
    });

    textureGrid.appendChild(card);
  });
}

function buildPaletteSwatches(): void {
  swatchesContainer.innerHTML = "";
  PRESET_SWATCHES.forEach((preset) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "swatch";
    btn.setAttribute("role", "radio");
    btn.dataset.hex = preset.hex;
    btn.style.backgroundColor = preset.hex;
    btn.setAttribute("aria-checked", "false");
    btn.addEventListener("click", () => {
      syncColorControls(preset.hex);
      queuePatch({ tint_hex: preset.hex });
    });
    swatchesContainer.appendChild(btn);
  });
}

function bindEvents(): void {
  const currentWin = getCurrentWindow();

  window.addEventListener("contextmenu", (event) => event.preventDefault());

  headerEl.addEventListener("mousedown", (event: MouseEvent) => {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest("button")) return;
    void currentWin.startDragging();
  });

  closeBtn.addEventListener("click", () => {
    void invoke("close_settings_window");
  });

  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      void invoke("close_settings_window");
    }
  });

  langButtons.forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.dataset.lang as "zh" | "en" | undefined;
      if (target) {
        void invoke("update_settings", { patch: { language: target } });
      }
    });
  });

  blurRange.addEventListener("input", () => {
    const val = Number(blurRange.value);
    blurValue.textContent = `${val}%`;
    setSliderFill(blurRange);
    queuePatch({ blur_strength: val });
  });

  opacityRange.addEventListener("input", () => {
    const pct = Number(opacityRange.value);
    opacityValue.textContent = `${pct}%`;
    setSliderFill(opacityRange);
    queuePatch({ opacity: pct / 100 });
  });

  customColorToggle.addEventListener("click", () => {
    const nextOpen = customDrawer.hidden;
    customDrawer.hidden = !nextOpen;
    customColorToggle.setAttribute("aria-expanded", String(nextOpen));
    fitWindowHeight();
  });

  const emitCustomHsl = (source: "hue" | "saturation" | "lightness") => {
    customHue = Number(hueRange.value);
    customSat = Number(saturationRange.value);
    customLightness = Number(lightnessRange.value);
    if (source === "hue") {
      if (customSat < 15) {
        customSat = 55;
        saturationRange.value = "55";
      }
      if (customLightness > 88 || customLightness < 14) {
        customLightness = 75;
        lightnessRange.value = "75";
      }
    }
    setSliderFill(saturationRange);
    setSliderFill(lightnessRange);
    const hex = hslToHex({ h: customHue, s: customSat, l: customLightness });
    updateColorReadout(hex);
    hexInput.value = hex;
    queuePatch({ tint_hex: hex });
  };

  hueRange.addEventListener("input", () => emitCustomHsl("hue"));
  saturationRange.addEventListener("input", () => emitCustomHsl("saturation"));
  lightnessRange.addEventListener("input", () => emitCustomHsl("lightness"));

  hexInput.addEventListener("input", () => {
    const normalized = normalizeHex(hexInput.value);
    if (normalized) {
      updateColorReadout(normalized);
      queuePatch({ tint_hex: normalized });
    }
  });

  toggleOnTopBtn.addEventListener("click", () => {
    if (!currentState) return;
    void invoke("update_settings", {
      patch: { always_on_top: !currentState.settings.always_on_top },
    });
  });

  toggleFullscreenBtn.addEventListener("click", () => {
    void invoke("toggle_fullscreen");
  });

  modeButtons.forEach((btn) => {
    btn.addEventListener("click", () => {
      const mode = btn.dataset.mode as LinuxBlurMode | undefined;
      if (!mode) return;
      void invoke("update_settings", { patch: { linux_blur_mode: mode } });
    });
  });

  const bindExtensionAction = (
    button: HTMLButtonElement,
    command: "install_gnome_extension" | "uninstall_gnome_extension",
  ) => {
    button.addEventListener("click", async () => {
      installExtBtn.disabled = true;
      uninstallExtBtn.disabled = true;
      try {
        const snapshot = await invoke<StateSnapshot>(command);
        renderState(snapshot);
      } catch (err) {
        extNoticeEl.textContent = String(err);
        extNoticeEl.className = "status-notice";
        extNoticeEl.hidden = false;
        fitWindowHeight();
      } finally {
        installExtBtn.disabled = false;
        uninstallExtBtn.disabled = false;
      }
    });
  };

  bindExtensionAction(installExtBtn, "install_gnome_extension");
  bindExtensionAction(uninstallExtBtn, "uninstall_gnome_extension");

  resetBtn.addEventListener("click", () => {
    void invoke("reset_settings");
  });

  quitBtn.addEventListener("click", () => {
    void invoke("quit_app");
  });
}

async function init(): Promise<void> {
  buildTextureCards();
  buildPaletteSwatches();
  bindRadioGroupKeyboardNav(textureGrid, ".texture-card");
  bindRadioGroupKeyboardNav(swatchesContainer, ".swatch");
  bindEvents();

  await listen<StateSnapshot>("frosted://settings-changed", (event) => {
    renderState(event.payload);
  });

  const snapshot = await invoke<StateSnapshot>("get_state");
  renderState(snapshot);
}

void init();
