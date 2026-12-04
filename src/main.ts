import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { computeGlassVisuals } from "./shared/palette";
import type {
  BackdropPayload,
  ResizeDirection,
  StateSnapshot,
} from "./shared/types";

const surfaceEl = document.getElementById("glass-surface") as HTMLElement;
const canvasEl = document.getElementById("backdrop-canvas") as HTMLCanvasElement;

let currentSnapshot: StateSnapshot | null = null;
let capturedImage: HTMLImageElement | null = null;

function drawCapturedBackdrop(): void {
  const ctx = canvasEl.getContext("2d");
  if (!ctx) return;

  if (!capturedImage) {
    ctx.clearRect(0, 0, canvasEl.width, canvasEl.height);
    canvasEl.classList.remove("has-image");
    return;
  }

  const width = Math.max(1, Math.round(surfaceEl.clientWidth));
  const height = Math.max(1, Math.round(surfaceEl.clientHeight));
  if (canvasEl.width !== width || canvasEl.height !== height) {
    canvasEl.width = width;
    canvasEl.height = height;
  }

  ctx.clearRect(0, 0, width, height);
  ctx.drawImage(capturedImage, 0, 0, width, height);
  canvasEl.classList.add("has-image");
}

function applyVisuals(snapshot: StateSnapshot): void {
  currentSnapshot = snapshot;
  const { settings } = snapshot;
  const showCaptured =
    Boolean(capturedImage) &&
    settings.blur_strength > 0 &&
    settings.linux_fallback_mode !== "frost_only";

  const visuals = computeGlassVisuals(settings, showCaptured);
  const root = document.documentElement;
  root.style.setProperty("--glass-radius", `${visuals.cornerRadiusPx}px`);
  root.style.setProperty("--glass-tint", visuals.tintRgba);
  root.style.setProperty("--glass-blur-px", `${visuals.blurPx}px`);
  root.style.setProperty("--glass-grain-opacity", `${visuals.grainOpacity}`);
  root.style.setProperty("--glass-rim-highlight", visuals.rimHighlight);
  root.style.setProperty("--glass-rim-outer", visuals.rimOuter);

  surfaceEl.classList.toggle("is-fullscreen", settings.bounds.fullscreen);

  if (!showCaptured) {
    canvasEl.classList.remove("has-image");
  } else {
    drawCapturedBackdrop();
  }
}

function bindWindowInteractions(): void {
  const currentWin = getCurrentWindow();

  surfaceEl.addEventListener("mousedown", (event: MouseEvent) => {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement | null;
    if (target?.dataset.resize) return;

    void invoke("close_settings_popover");
    void currentWin.startDragging();
  });

  const handles = document.querySelectorAll<HTMLElement>("[data-resize]");
  handles.forEach((handle) => {
    handle.addEventListener("mousedown", (event: MouseEvent) => {
      if (event.button !== 0) return;
      event.stopPropagation();
      void invoke("close_settings_popover");
      const direction = handle.dataset.resize as ResizeDirection | undefined;
      if (direction) {
        void currentWin.startResizeDragging(direction);
      }
    });
  });

  window.addEventListener("contextmenu", (event: MouseEvent) => {
    event.preventDefault();
    void invoke("open_settings_popover", {
      cursorX: event.clientX,
      cursorY: event.clientY,
    });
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

  window.addEventListener("resize", () => {
    if (capturedImage) {
      drawCapturedBackdrop();
    }
  });
}

async function init(): Promise<void> {
  bindWindowInteractions();

  await listen<StateSnapshot>("frosted://settings-changed", (event) => {
    applyVisuals(event.payload);
  });

  await listen<BackdropPayload>("frosted://backdrop-updated", (event) => {
    const { data_url } = event.payload;
    if (!data_url) {
      capturedImage = null;
      if (currentSnapshot) applyVisuals(currentSnapshot);
      return;
    }

    const img = new Image();
    img.onload = () => {
      capturedImage = img;
      if (currentSnapshot) {
        applyVisuals(currentSnapshot);
      }
    };
    img.src = data_url;
  });

  const snapshot = await invoke<StateSnapshot>("get_state");
  applyVisuals(snapshot);
}

void init();
