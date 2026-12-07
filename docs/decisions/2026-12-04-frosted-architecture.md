# Decision record: Frosted cross-platform desktop frosted-glass overlay architecture

- **Date:** 2026-12-04
- **Decided by:** jovijovi
- **Prepared with:** Antigravity
- **Status:** Confirmed

## Context

Build **Frosted**, a cross-platform frameless desktop frosted-glass overlay application (`Linux AppImage`, `macOS`, `Windows`) designed to be placed over any region of the desktop or fullscreen to blur and obscure underlying desktop content. The window must be frameless, resizable (minimum `128×128`), fullscreen-capable, and offer a right-click settings menu for blur intensity, frost color palette, opacity, always-on-top, and related controls. The primary local development environment is Ubuntu GNOME 50.1 on Wayland, where native Wayland background blur (`ext-background-effect-v1`) is not yet available in Mutter (debuts in GNOME 51).

## Decisions

| # | Question | Choice | Why | Other options considered |
|---|----------|--------|-----|--------------------------|
| 1 | Behind-window blur implementation strategy | Hybrid mode: OS-native real-time compositor blur + fallback desktop capture blur | Took the recommendation — native 60fps zero-permission blur on macOS/Windows and blur-capable Linux compositors (KDE, Hyprland, GNOME 51+, X11 picom), plus real Gaussian desktop blur fallback on Ubuntu GNOME 50 | Native compositor blur only — cannot blur underlying windows on Ubuntu GNOME 50; Capture + GPU blur everywhere — requires macOS Screen Recording permission and causes Wayland feedback issues |
| 2 | Cross-platform application stack | Tauri v2 (Rust backend + TypeScript/HTML/CSS frontend) | Took the recommendation — small AppImage (~10–20 MB), low idle RAM (~30–50 MB) for an always-on desktop utility, direct Rust access to OS window/blur APIs, crisp Web UI for sliders and color picker | Electron — large bundle (~90–120 MB) and higher idle RAM; Pure Rust native GUI — slower to craft polished popovers, color pickers, and CJK typography |
| 3 | Right-click settings menu form factor | Independent borderless floating settings child window | Took the recommendation — opens next to the pointer with screen-edge clamping and remains completely usable even when the main frosted window is shrunk to the `128×128` minimum | OS native menu + separate settings dialog — adds an extra click for sliders and custom color selection |
| 4 | Extra usability features | System tray icon + automatic persistence of window bounds and appearance settings | Took the recommendation — restores position and frost look across restarts, and keeps control accessible when fullscreen or obscured | Multi-instance frosted panes, click-through lock, gesture shortcuts — deferred to keep v1 focused |
| 5 | Interface language | Bilingual Simplified Chinese & English (follows system locale by default, switchable in settings) | Took the recommendation — works naturally on Chinese desktops and for international users with minimal overhead | Chinese only; English only |
| 6 | Linux GNOME 50 capture fallback refresh trigger | **Updated 2026-12-07:** Default to `frost_only` (zero shutter flash) + one-click manual capture + loop-safe `auto_capture` (`CaptureGate`: 800ms debounce, 900ms post-show suppression, 4px jitter dedup, 1500ms cooldown) | GNOME Shell `org.freedesktop.portal.Screenshot` plays a mandatory full-screen white shutter flash on every call, so defaulting to `frost_only` eliminates unwanted flashing while keeping manual and auto capture available on demand | Original default `auto_capture` (~300ms debounce) — caused repeated white shutter flashes on GNOME 50 |
| 7 | Build & cross-platform packaging | Install Tauri Linux dev deps locally to build & verify Linux AppImage + add GitHub Actions workflow for Linux/macOS/Windows | Took the recommendation — verifies real Linux AppImage locally while automating `.dmg` and `.msi`/`.exe` builds in CI | Local Linux only — no automated macOS/Windows packages; CI-only without local Linux deps — cannot run or verify Linux build locally |

## Defaults filled in by the agent

- **App identity**: Named `Frosted` with bundle identifier `io.github.jovijovi.frosted` — matches the repository name cleanly. Change it in `src-tauri/tauri.conf.json`.
- **Window geometry & chrome**: Default size `420×300`, hard minimum `128×128`, drag anywhere on the surface to move, 8-directional edge/corner resize handles, `12px` rounded corners and hairline glass highlight while windowed, square/borderless when fullscreen — keeps the frameless glass findable on pure light or dark desktops. Change defaults in `src-tauri/src/config.rs` and `src/styles/`.
- **Linux XWayland positioning bridge**: When running on Wayland and `DISPLAY` (XWayland) is available, prefer `GDK_BACKEND=x11` unless `GDK_BACKEND` is explicitly set — Wayland `xdg_toplevel` hides global coordinates and blocks cursor-anchored floating popovers, saved position restoration, and exact multi-monitor screenshot crops, while XWayland also lets KWin honor `_KDE_NET_WM_BLUR_BEHIND_REGION`. Override anytime via `GDK_BACKEND=wayland`.
- **Linux native blur detection**: Inspect `_NET_WM_CM_S{n}` compositor name (`KWin`, `picom`, `compton`) so native X11 blur is only assumed when actively driven; desktops without it (including Ubuntu GNOME 50) default to flash-free pure frosted-grain mode (`frost_only`), while `CaptureGate` (post-show suppression window, rectangle jitter deduplication, 800ms debounce, and 1500ms cooldown) prevents screenshot-flash feedback loops when manual or auto capture is enabled.
- **macOS continuous blur**: Drive `CGSSetWindowBackgroundBlurRadius` (0–64 px) after `main_win.show()` (when `NSWindow.windowNumber` is assigned) without stacking fixed `NSVisualEffectView` vibrancy on top, falling back to `Effect::UnderWindowBackground` only if the CoreGraphics call fails.
- **Frontend toolchain**: Vite + TypeScript + vanilla CSS (`pnpm`) — avoids heavy framework runtime overhead for a tiny utility window.
- **Preset palette**: 6 curated glass tints (Ice White, Mist Grey, Deep Smoke, Warm Sand, Glacier Blue, Soft Mint) plus custom HEX/color picker and subtle frosted grain — gives immediate tasteful options out of the box. Change presets in `src/shared/palette.ts`.

## Agreed plan

1. Initialize local Git repository (`main`) and work in dedicated worktree `../frosted-worktrees/frosted-app` (`feat/frosted-app`).
2. Scaffold Tauri v2 + Vite + TypeScript project, app icons, and multi-platform bundle configuration.
3. Implement Rust backend: persistent `config` module, cross-platform `backdrop` engine (macOS/Windows/Linux native + Linux capture fallback with multi-monitor crop), frameless window/popover/tray orchestration.
4. Implement frontend: main frosted glass surface window and independent floating settings popover window with bilingual i18n.
5. Add unit tests (Rust + TypeScript) and GitHub Actions workflow (`.github/workflows/build.yml`) for Linux AppImage, macOS, and Windows.
6. Verify tests and local Linux AppImage build once system dev packages are installed, then run code review.

## Open questions

- Whether to create a remote GitHub repository `jovijovi/frosted`, push `feat/frosted-app`, and open a PR — decided by the user after local build & review complete.
- Native visual feel on physical macOS and Windows machines — verified by the user via CI artifacts or on target hardware.

## Follow-ups

- User installs Linux Tauri development packages (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxdo-dev`, `libssl-dev`, `patchelf`, `build-essential`) for local Linux AppImage compilation.
- Run macOS `.dmg` and Windows `.msi`/`.exe` builds through `.github/workflows/build.yml`.
