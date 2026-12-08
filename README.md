<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="88" height="88" alt="Frosted app icon" />

<h1>Frosted</h1>

<p>
  <strong>A lightweight, frameless frosted-glass desktop overlay with real-time native blur and 12 architectural glass textures.</strong>
</p>

<p>
  <a href="https://v2.tauri.app/"><img src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" /></a>
  <img src="https://img.shields.io/badge/Rust-2021-DEA584?style=flat-square&logo=rust&logoColor=1E293B" alt="Rust 2021" />
  <img src="https://img.shields.io/badge/TypeScript-5.9-3178C6?style=flat-square&logo=typescript&logoColor=white" alt="TypeScript" />
  <img src="https://img.shields.io/badge/Platform-Linux%20%C2%B7%20macOS%20%C2%B7%20Windows-475569?style=flat-square" alt="Platforms: Linux, macOS, Windows" />
  <a href="./LICENSE"><img src="https://img.shields.io/badge/License-MIT-10B981?style=flat-square" alt="MIT License" /></a>
</p>

<p>
  <strong>English</strong> · <a href="./README.zh-CN.md">简体中文</a>
</p>

<p>
  <a href="#features">Features</a> ·
  <a href="#glass-textures">Textures</a> ·
  <a href="#how-it-works">How It Works</a> ·
  <a href="#usage--controls">Usage</a> ·
  <a href="#ai-agent--cli-control">AI &amp; CLI</a> ·
  <a href="#development--building">Development</a> ·
  <a href="#license">License</a>
</p>

</div>

---

## Why Frosted?

Whether you are screen-sharing, recording a demo, working in an open office, or simply blocking out visual clutter to stay focused, **Frosted** places a clean, resizable pane of frosted glass over any region of your desktop—or across your entire screen.

Built with **Tauri v2** (Rust + TypeScript + vanilla CSS), Frosted avoids heavyweight runtimes and brittle screenshot hacks, combining native OS behind-window GPU blur with a multi-layer foreground optical surface engine.

## Features

- **Frameless & Effortless Geometry** — Drag anywhere on the glass to reposition, resize smoothly from all 8 edges and corners (hard `128×128` minimum), or toggle borderless fullscreen (`F11` / `Esc`). No in-window right-click popup ever clutters the glass.
- **Tray-First Control Hub & Stay-Open Inspector** — Switch textures, color tints, always-on-top, or fullscreen directly from the system tray icon, or open the draggable floating **Settings** window for live fine-tuning without focus-loss hiccups.
- **12 Built-in Architectural Glass Textures** — Switch instantaneously between fine sandblasting, reeded glass, hammered cathedral relief, vintage begonia press, ice crackle, water ripples, and more—each with live specimen previews.
- **Curated Palette & Custom Color** — 6 optical presets (*Ice White*, *Mist Grey*, *Deep Smoke*, *Warm Sand*, *Glacier Blue*, *Soft Mint*) plus an inline **HSL / HEX** picker with automatic light/dark luminance calibration.
- **Zero-Flash Native Backdrop Blur** — True real-time behind-window blur on **macOS**, **Windows**, **Linux Wayland**, **Linux X11**, and **GNOME 45–50** (user-selectable Standalone mode or built-in opt-in GNOME Shell extension).
- **Persistent & Bilingual** — Automatically persists window position, size, fullscreen state, texture, tint, opacity, and blur intensity via atomic file writes. Follows your system locale by default and switches cleanly between **English** and **Simplified Chinese** in Settings.
- **AI Agent & CLI Control** — Ships with a built-in local IPC control plane, `frosted ctl` CLI subcommands, and a standard stdio **MCP Server** (`frosted mcp`) so AI agents and local scripts can show, hide, align across monitors, and restyle the frosted pane in real time.

## Glass Textures

Every texture is rendered in pure CSS and inline SVG with zero external image assets and responds smoothly across `0–100%` **Frost Intensity** on both light and dark tints.

| Preview | Texture | Optical Character |
| :---: | :--- | :--- |
| <img src="docs/assets/textures/sandblasted.webp" width="128" height="67" alt="Fine Sandblast texture preview" /> | **Fine Sandblast** | Uniform silky acid-etched micro-grain for clean everyday privacy |
| <img src="docs/assets/textures/coarse_frost.webp" width="128" height="67" alt="Coarse Frost texture preview" /> | **Coarse Frost** | Deep crystalline frosted speckle with crisp icy scattering |
| <img src="docs/assets/textures/reeded.webp" width="128" height="67" alt="Reeded Glass texture preview" /> | **Reeded Glass** | Classic architectural vertical fluted ribs with directional sheen |
| <img src="docs/assets/textures/privacy_grid.webp" width="128" height="67" alt="Privacy Grid texture preview" /> | **Privacy Grid** | Embossed square glass-block grid that breaks up fine text |
| <img src="docs/assets/textures/diagonal_weave.webp" width="128" height="67" alt="Diagonal Satin texture preview" /> | **Diagonal Satin** | Cross-hatched 45° diamond weave with satin bevel highlights |
| <img src="docs/assets/textures/smooth.webp" width="128" height="67" alt="Smooth Mist texture preview" /> | **Smooth Mist** | Minimalist uniform Gaussian diffusion without surface pattern |
| <img src="docs/assets/textures/cathedral.webp" width="128" height="67" alt="Cathedral texture preview" /> | **Cathedral** | Organic hammered relief via dual-angle SVG alpha specular lighting |
| <img src="docs/assets/textures/raindrop.webp" width="128" height="67" alt="Rain Glass texture preview" /> | **Rain Glass** | Vertical streaked raindrop rivulets with directional refraction |
| <img src="docs/assets/textures/begonia.webp" width="128" height="67" alt="Begonia Press texture preview" /> | **Begonia Press** | Heritage embossed floral-petal glass pattern |
| <img src="docs/assets/textures/diamond_facet.webp" width="128" height="67" alt="Diamond Prism texture preview" /> | **Diamond Prism** | Faceted triangular prism lattice catching crisp light reflections |
| <img src="docs/assets/textures/ice_crackle.webp" width="128" height="67" alt="Ice Crackle texture preview" /> | **Ice Crackle** | Seamless periodic Voronoi glass-fracture facets |
| <img src="docs/assets/textures/water_ripple.webp" width="128" height="67" alt="Water Ripple texture preview" /> | **Water Ripple** | Fluid periodic sinusoidal wave ridges across the pane |

## How It Works

Frosted achieves realistic frosted glass across different operating systems through a **Dual-Pass Optical Architecture**: an OS-native **behind-window compositor blur pass** paired with a **four-layer foreground optical surface pass** inside the transparent WebView.

```mermaid
flowchart TB
    subgraph Control["Control & Persistence (Rust Core)"]
        TRAY["System Tray & Floating Settings"] --> STATE["AppState & Atomic settings.json"]
    end

    subgraph Pass1["Pass 1 · Behind-Window OS Compositor Blur (GPU)"]
        BG["Desktop & Underlying Windows"] --> DISPATCH{"OS & Session Dispatcher"}
        DISPATCH --> MAC["macOS · CGSSetWindowBackgroundBlurRadius"]
        DISPATCH --> WIN["Windows · DWM Blur / Acrylic"]
        DISPATCH --> WL["Linux Wayland · ext-background-effect-v1 / KWin"]
        DISPATCH --> X11["Linux X11 · _KDE_NET_WM_BLUR_BEHIND_REGION"]
        DISPATCH --> GNOME["GNOME 45–50 · Standalone or Shell.BlurEffect v2"]
    end

    subgraph Pass2["Pass 2 · Foreground Optical Surface (WebView)"]
        L1["1. #tint-layer · Base color & adaptive veil"] --> L2["2. #haze-layer · Ambient milky light scatter"]
        L2 --> L3["3. #texture-layer · 12 CSS/SVG glass textures"]
        L3 --> L4["4. #rim-layer · Dual-contrast optical hairline edge"]
    end

    STATE -->|"Native blur radius & tint"| DISPATCH
    STATE -->|"frosted://settings-changed"| L1
    MAC --> L1
    WIN --> L1
    WL --> L1
    X11 --> L1
    GNOME --> L1
    L4 --> FINAL["Final Frameless Frosted Glass Overlay"]
```

### 1. Behind-Window Compositor Blur (Pass 1)

Unlike tools that periodically capture screenshots behind the window—which cause jarring screen flashes, stale frames, and high CPU usage—Frosted delegates live background blurring directly to the host compositor:

| Platform / Session | Compositor Mechanism | Intensity Mapping | Notes |
| :--- | :--- | :--- | :--- |
| **macOS 11+** | CoreGraphics `CGSSetWindowBackgroundBlurRadius` | `0–64 px` continuous radius | Falls back to `NSVisualEffectView` (`UnderWindowBackground`) if unavailable |
| **Windows 10 / 11** | DWM `Effect::Blur` / `Effect::Acrylic` | `1–35%` Blur · `36–100%` Acrylic | Dynamically blends RGBA tint alpha into the DWM material |
| **Linux · Modern Wayland** | `ext-background-effect-v1` (GNOME 51+, KWin 6.5+, Niri, COSMIC) & `org_kde_kwin_blur_manager` (KDE 5/6) | Compositor-native blur region | Bound directly onto GTK's `wl_surface` with per-surface proxy caching |
| **Linux · X11** | `_KDE_NET_WM_BLUR_BEHIND_REGION` | Compositor-native blur region | Auto-detects `_NET_WM_CM_S{n}` compositors (`KWin`, `picom`, `compton`) |
| **Linux · GNOME 45–50** | **Standalone Mode** (default) or **Companion Extension v2** (`Shell.BlurEffect`) | `0–120` GPU blur radius (via D-Bus) | User-selectable in Settings; zero extensions or background D-Bus worker overhead in Standalone mode |

> [!TIP]
> **Using GNOME 45–50?** Frosted defaults to **Standalone Mode** (zero extensions required, also compatible with *Blur My Shell*). Whenever you want 60fps real-time GPU behind-window blur, open **Settings** from the tray icon to install or uninstall the built-in companion extension (`frosted-blur@jovijovi` in `~/.local/share/gnome-shell/extensions/frosted-blur@jovijovi/`) in one click (on GNOME Wayland, log out and back in once so GNOME Shell loads the extension).

### 2. Four-Layer Foreground Optical Surface (Pass 2)

Real architectural glass does not merely apply a Gaussian blur—it tints, scatters ambient light, refracts through surface relief, and catches light along its bevelled edge. Inside the transparent frameless WebView, `computeGlassVisuals()` (`src/shared/palette.ts`) drives four stacked layers:

1. **`#tint-layer`** — Applies the chosen glass color and translucency (`5–100%`). When GPU compositor blur is active, opacity maps 1:1 to your slider; in Standalone mode, **Frost Intensity** smoothly reinforces an adaptive privacy veil while never clamping high user opacities (`96–100%`) downward.
2. **`#haze-layer`** — Renders multi-angle radial and diagonal milky light diffusion, automatically switched between `light` and `dark` optical calibrations using relative color luminance (`< 0.45`).
3. **`#texture-layer`** — Overlays the selected architectural texture (pure CSS gradients & inline SVG `<feSpecularLighting>` / Voronoi / Bézier patterns), scaled continuously via an ease-out curve (`blurRatio ** 0.55`) so `0% → 1%` transitions smoothly with no sudden pop.
4. **`#rim-layer`** — Draws an inset dual-contrast hairline rim (`1px` outer dark edge + `2px` inner bright specular highlight) so the frameless pane remains cleanly visible over both pure white and pure black desktops, and disappears automatically in fullscreen.

### 3. Technical Deep Dives

<details>
<summary><strong>How GNOME Extension v2 eliminates partial-damage "ghost borders"</strong></summary>

<br />

On GNOME 45–50, `Shell.BlurEffect(BACKGROUND)` blurs the framebuffer behind the Frosted window (`clutter_blit_node_new`) clipped to the current frame's incremental damage rectangle. Whenever a window underneath partially repaints (a blinking cursor, hover outline, or video tile), Mutter blurs only that small clip while sampling stale pixels just outside it—producing faint, persistent ghost outlines of occluded windows that ironically vanish in full-frame screenshots.

Frosted's built-in **v2** extension (`src-tauri/gnome-extension/extension.js`) solves this at the compositor level:
- While blur is enabled (`radius > 0`) for an active Frosted window, it listens for window actor activity (`damaged`, geometry, and visibility) plus `global.display` focus and stacking-order changes, filtering repaints to actors whose bounds overlap Frosted's frame rectangle padded by the blur radius.
- On matching updates, it synchronously calls `effect.queue_repaint()` (coalesced once per compositor frame via `stage::after-update`), prompting Mutter to expand the redraw clip to the full Frosted backdrop before blurring.
- When blur is disabled, **Standalone Mode** is active, or the Frosted window actor is closed/destroyed, all active watchers are completely detached for zero idle overhead.

</details>

<details>
<summary><strong>Why Frosted automatically chooses Wayland vs. XWayland on Linux</strong></summary>

<br />

At startup (`prepare_display_backend` in `src-tauri/src/backdrop/linux.rs`, probing via `wayland.rs` and deciding via `policy.rs`), Frosted inspects the active Wayland globals before initializing GTK:
- If `GDK_BACKEND` is explicitly set by the user, Frosted honors it.
- If the Wayland compositor advertises `ext-background-effect-v1` or `org_kde_kwin_blur_manager`, Frosted runs on **native Wayland** so it can bind the blur protocol directly to GTK's `wl_surface`.
- Otherwise (such as GNOME 45–50, where Mutter does not yet expose `ext-background-effect-v1`), Frosted prefers **XWayland** (`GDK_BACKEND=x11`) when `DISPLAY` is available—enabling deterministic restoration of saved `(x, y)` window coordinates and accurate side-docked placement of the floating Settings inspector.

</details>

<details>
<summary><strong>Why all controls live in the System Tray instead of an in-window right-click menu</strong></summary>

<br />

Transient right-click popovers spawned from frameless transparent windows suffer from focus-stealing and premature auto-hide races under Wayland / XWayland window managers. Moving every quick control into the native system tray—and turning **Settings** into an independent, draggable, stay-open inspector window (`skipTaskbar: false` while visible, closed explicitly via `×` or `Esc`)—guarantees rock-solid keyboard and pointer focus even while repositioning or resizing the frosted overlay.

</details>

## Usage & Controls

| Action | Control |
| :--- | :--- |
| **Move frosted pane** | Left-click and drag anywhere inside the glass surface |
| **Resize frosted pane** | Drag any of the 8 edges or corners (minimum `128×128`) |
| **Toggle fullscreen** | Press `F11` (or click **Fullscreen** in the tray menu) |
| **Exit fullscreen** | Press `Esc` |
| **Quick switch texture / tint** | Open the **System Tray** icon → **Frost Texture ▸** or **Frost Palette ▸** |
| **Fine-tune appearance** | Open the **System Tray** icon → **Open Settings…** |
| **Reset look (keep window bounds)** | **System Tray** → **Reset Appearance** |

### Configuration Persistence

Settings are saved automatically via atomic writes (`tmp` → `rename`); valid external edits are loaded and sanitized, while corrupt or invalid JSON recovers gracefully to defaults:

| OS | Settings Path |
| :--- | :--- |
| **Linux** | `~/.config/io.github.jovijovi.frosted/settings.json` |
| **macOS** | `~/Library/Application Support/io.github.jovijovi.frosted/settings.json` |
| **Windows** | `%APPDATA%\io.github.jovijovi.frosted\settings.json` |

## AI Agent & CLI Control

The same `frosted` executable (including the single-file Linux AppImage) includes a built-in local-only control plane (`Unix Domain Socket` with `0600` permissions on Linux/macOS; authenticated `127.0.0.1` loopback with per-session token on Windows). Re-launching `frosted` while it is already running focuses the existing overlay instead of spawning a duplicate window.

### MCP Server (AI Agents)

Point any MCP-compatible client (Antigravity, Claude Desktop, Cursor, Claude Code, etc.) at `frosted mcp` (or your AppImage path):

```json
{
  "mcpServers": {
    "frosted": {
      "command": "/path/to/Frosted.AppImage",
      "args": ["mcp"]
    }
  }
}
```

| MCP Tool | Purpose |
| :--- | :--- |
| `frosted_get_state` | Read live visibility, appearance settings, backdrop blur strategy, monitors, and texture/palette presets |
| `frosted_set_visibility` | Show, hide, or toggle the overlay (`show` / `toggle` auto-launch Frosted by default) |
| `frosted_set_appearance` | Update `texture` (12 presets), `blur_strength`, `opacity`, `tint_hex`, `always_on_top`, `fullscreen`, or `language` |
| `frosted_set_bounds` | Move/resize via semantic monitor alignment (`monitor` + `align`, e.g. `right_half`, `bottom_right`, `center`, `full`) or explicit coordinates |
| `frosted_reset_appearance` | Reset glass appearance to defaults while keeping window bounds |
| `frosted_quit` | Save settings and exit the running Frosted instance |

> [!NOTE]
> System-level GNOME extension installation/uninstallation is intentionally kept human-only in the Settings UI and is not exposed to MCP or CLI callers.

### CLI Subcommands (`frosted ctl`)

```bash
# Inspect status and monitors (JSON supported on every command)
frosted ctl status --json
frosted ctl monitors

# Show, dock to the right half of monitor 0, and style in real time
frosted ctl show
frosted ctl bounds --monitor 0 --align right-half
frosted ctl set --texture cathedral --blur 80 --opacity 60 --tint "#1E293B"

# Hide or exit cleanly
frosted ctl hide
frosted ctl quit
```

## Development & Building

### Prerequisites

- **Node.js** 20+ (CI uses Node 22) and **pnpm** 10+
- **Rust** stable toolchain (`cargo`, `rustc`)

<details>
<summary><strong>Linux (Ubuntu / Debian) system dependencies</strong></summary>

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

</details>

### Run & Test Locally

```bash
# Install frontend dependencies
pnpm install

# Frontend typecheck, unit tests, and production bundle
pnpm typecheck
pnpm test
pnpm build

# Rust backend unit tests
cargo test --manifest-path src-tauri/Cargo.toml

# Launch Frosted in live dev mode
pnpm tauri dev
```

### Package Installers

```bash
# Linux AppImage
pnpm tauri build --bundles appimage

# macOS (.dmg)
pnpm tauri build --bundles dmg

# Windows (.exe NSIS & .msi)
pnpm tauri build --bundles nsis,msi
```

Automated CI verification and cross-platform packaging (**Linux AppImage**, **macOS Universal `.dmg`**, and **Windows `.exe` / `.msi`**) are configured in [`.github/workflows/build.yml`](./.github/workflows/build.yml).

### Versioning & Releases (`x.y.z.build`)

Frosted uses a four-part version (`MAJOR.MINOR.PATCH.BUILD`) managed from a single source of truth in [`VERSION`](./VERSION). `scripts/version.py` keeps SemVer (`x.y.z`) synchronized across `package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and `src-tauri/tauri.conf.json`, while writing `build` to macOS `bundleVersion` and the full `x.y.z.build` to Windows MSI `wix.version`. At compile time, `src-tauri/build.rs` injects `FROSTED_FULL_VERSION` so `frosted --version` and `frosted mcp` report the full four-part version.

```bash
# Bump build/patch/minor/major (globally increments build by +1; supports --build N)
pnpm version:bump build      # e.g. 0.1.0.0 -> 0.1.0.1
pnpm version:bump patch      # e.g. 0.1.0.1 -> 0.1.1.2
pnpm version:bump minor      # e.g. 0.1.1.2 -> 0.2.0.3

# Re-sync all manifests from VERSION or verify consistency
pnpm version:sync
pnpm version:check

# After merging the version-bump PR into main, create & push vX.Y.Z.BUILD
# to build all 3 platforms and create a Draft GitHub Release
pnpm release:tag --push
```

## Project Structure

```text
frosted/
├── src/                        # Frontend TypeScript & optical CSS/SVG engine
│   ├── main.ts                 # Frameless glass overlay window controller
│   ├── settings.ts             # Stay-open floating Settings inspector
│   ├── shared/                 # Palette math, glass visual model, bilingual i18n
│   └── styles/                 # Multi-layer glass chrome & 12 architectural textures
├── src-tauri/
│   ├── src/
│   │   ├── backdrop/           # macOS, Windows, Wayland, X11 & GNOME blur dispatchers
│   │   ├── control/            # Local IPC server/client, `frosted ctl` CLI & `frosted mcp` server
│   │   ├── config.rs           # AppSettings, FrostTexture presets & atomic store
│   │   └── tray.rs             # Bilingual system tray menu & submenus
│   └── gnome-extension/        # Embedded GNOME 45–50 companion extension (v2)
├── scripts/                    # Four-part version manager (`version.py`) & unit tests
├── VERSION                     # Single source of truth for `x.y.z.build`
└── docs/
    ├── assets/                 # Glass texture preview thumbnails
    └── decisions/              # Architecture Decision Record (ADR)
```

## Architecture Decision Record

For full design context and trade-offs across platforms, see [docs/decisions/2026-12-04-frosted-architecture.md](./docs/decisions/2026-12-04-frosted-architecture.md).

## License

Copyright © 2026 [jovijovi](https://github.com/jovijovi).

Licensed under the **MIT License** — see [LICENSE](./LICENSE) for details.
