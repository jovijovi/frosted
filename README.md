# Frosted

A lightweight, cross-platform frameless frosted-glass desktop overlay built with **Tauri v2**, designed to blur and obscure any region of your desktop—or your entire screen—for privacy and focus.

一款轻量、跨平台的无边框桌面磨砂玻璃遮挡工具（基于 **Tauri v2**），可任意摆放在桌面局部或全屏覆盖，模糊遮挡底层桌面内容。

## Features

- **Frameless & Resizable**: Borderless frosted glass pane with drag-anywhere movement, 8-directional edge/corner resizing, a hard `128×128` minimum size, and fullscreen mode (`Esc` exits fullscreen, `F11` toggles fullscreen).
- **Floating Right-Click Settings**: Right-click anywhere inside the glass to open an independent borderless settings popover positioned next to the pointer (stays fully usable even at `128×128`):
  - **Blur Intensity** (`0–100%`)
  - **Frost Palette** (6 curated tints + inline custom Hue / Saturation / Lightness / HEX picker)
  - **Opacity** (`5–100%`)
  - **Always on Top** & **Fullscreen** toggles
  - **Bilingual UI** (Simplified Chinese / English, follows system locale by default)
- **System Tray & Persistence**: Automatically saves and restores window position, size, and appearance across restarts, with quick controls in the system tray.
- **Zero-Flash Cross-Platform Native Backdrop Blur**:
  - **macOS**: Continuous native CoreGraphics behind-window Gaussian blur (`CGSSetWindowBackgroundBlurRadius`, 0–64 px) with `NSVisualEffectView` fallback.
  - **Windows**: Native DWM Blur / Acrylic with dynamic tint composition.
  - **Linux (AppImage)**:
    - **Native Wayland**: Direct client bindings for `ext-background-effect-v1` (GNOME 51+, KWin 6.5+, Niri, COSMIC) and `org_kde_kwin_blur_manager` (KDE Plasma 5/6).
    - **Native X11**: Automatic `_NET_WM_CM_S{n}` detection (`KWin`, `picom`, `compton`) applying `_KDE_NET_WM_BLUR_BEHIND_REGION`.
    - **GNOME 45–50 (User-Selectable)**: Choose directly in the right-click settings panel between **Standalone mode** (zero extensions, flash-free translucent frost—also compatible with *Blur My Shell*) or **Frosted GNOME Extension** (built-in companion extension installed on demand to `~/.local/share/gnome-shell/extensions/frosted-blur@jovijovi/` for 60fps GPU `Shell.BlurEffect` with live D-Bus blur-radius control, uninstallable in one click).

## Development

### Prerequisites

- **Node.js** 20+ & **pnpm**
- **Rust** toolchain (`cargo`, `rustc`)
- **Linux (Ubuntu / Debian)** build dependencies:
  ```bash
  sudo apt update && sudo apt install -y \
    libwebkit2gtk-4.1-dev \
    libgtk-3-dev \
    libayatana-appindicator3-dev \
    librsvg2-dev \
    libxdo-dev \
    libssl-dev \
    patchelf \
    build-essential
  ```

### Run & Test

```bash
pnpm install

# Frontend typecheck, unit tests, and bundle
pnpm typecheck
pnpm test
pnpm build

# Rust unit tests
cd src-tauri && cargo test

# Launch desktop app in dev mode
pnpm tauri dev
```

### Build Packages

```bash
# Linux AppImage
pnpm tauri build --bundles appimage

# macOS (.dmg)
pnpm tauri build --bundles dmg

# Windows (.msi / .exe)
pnpm tauri build --bundles nsis,msi
```

Automated builds for Linux AppImage, macOS Universal `.dmg`, and Windows installers are configured in [`.github/workflows/build.yml`](.github/workflows/build.yml).

## Architecture Decision Record

See [docs/decisions/2026-12-04-frosted-architecture.md](docs/decisions/2026-12-04-frosted-architecture.md).
