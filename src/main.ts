import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { computeGlassVisuals } from "./shared/palette";
import type { ResizeDirection, StateSnapshot } from "./shared/types";

const surfaceEl = document.getElementById("glass-surface") as HTMLElement;
const hazeEl = document.getElementById("haze-layer") as HTMLElement;
const textureEl = document.getElementById("texture-layer") as HTMLElement;

let currentSnapshot: StateSnapshot | null = null;

function applyVisuals(snapshot: StateSnapshot): void {
  currentSnapshot = snapshot;
  const visuals = computeGlassVisuals(snapshot.settings, snapshot.backdrop);
  const root = document.documentElement;
  root.style.setProperty("--glass-radius", `${visuals.cornerRadiusPx}px`);
  root.style.setProperty("--glass-tint", visuals.tintRgba);
  root.style.setProperty("--glass-haze-opacity", `${visuals.hazeOpacity}`);
  root.style.setProperty("--glass-texture-opacity", `${visuals.textureOpacity}`);
  root.style.setProperty("--glass-rim-highlight", visuals.rimHighlight);
  root.style.setProperty("--glass-rim-outer", visuals.rimOuter);

  hazeEl.dataset.tone = visuals.tone;
  textureEl.dataset.texture = visuals.texture;
  textureEl.dataset.tone = visuals.tone;

  surfaceEl.classList.toggle("is-fullscreen", snapshot.settings.bounds.fullscreen);
}

function bindWindowInteractions(): void {
  const currentWin = getCurrentWindow();

  surfaceEl.addEventListener("mousedown", (event: MouseEvent) => {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement | null;
    if (target?.dataset.resize) return;

    void currentWin.startDragging();
  });

  const handles = document.querySelectorAll<HTMLElement>("[data-resize]");
  handles.forEach((handle) => {
    handle.addEventListener("mousedown", (event: MouseEvent) => {
      if (event.button !== 0) return;
      event.stopPropagation();
      const direction = handle.dataset.resize as ResizeDirection | undefined;
      if (direction) {
        void currentWin.startResizeDragging(direction);
      }
    });
  });

  // Suppress default WebView context menu; all options live in the system tray menu.
  window.addEventListener("contextmenu", (event: MouseEvent) => {
    event.preventDefault();
  });

  window.addEventListener("keydown", (event: KeyboardEvent) => {
    if (event.key === "Escape" && currentSnapshot?.settings.bounds.fullscreen) {
      event.preventDefault();
      void invoke("toggle_fullscreen");
    } else if (event.key === "F11") {
      event.preventDefault();
      void invoke("toggle_fullscreen");
    }
  });
}

async function init(): Promise<void> {
  bindWindowInteractions();

  await listen<StateSnapshot>("frosted://settings-changed", (event) => {
    applyVisuals(event.payload);
  });

  const snapshot = await invoke<StateSnapshot>("get_state");
  applyVisuals(snapshot);
}

void init();
