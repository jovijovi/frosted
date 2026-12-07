# Decision record: Frosted cross-platform desktop frosted-glass overlay architecture

- **Date:** 2026-12-04
- **Decided by:** jovijovi
- **Prepared with:** Antigravity
- **Status:** Confirmed

## Context

Build **Frosted**, a cross-platform frameless desktop frosted-glass overlay application (`Linux AppImage`, `macOS`, `Windows`) designed to be placed over any region of the desktop or fullscreen to blur and obscure underlying desktop content. The window must be frameless, resizable (minimum `128×128`), fullscreen-capable, and controlled reliably from the system tray menu and a floating settings window (blur intensity, frost texture, frost color palette, opacity, always-on-top, and related controls). The primary local development environment is Ubuntu GNOME 50.1 on Wayland, where native Wayland background blur (`ext-background-effect-v1`) is not yet available in Mutter (debuts in GNOME 51).

## Decisions

| # | Question | Choice | Why | Other options considered |
|---|----------|--------|-----|--------------------------|
| 1 | Behind-window blur implementation strategy | **Updated 2026-12-07:** Pure native compositor blur (zero screenshot hacks) + optional built-in GNOME 45–50 companion extension | Real-world testing on GNOME 50 showed `org.freedesktop.portal.Screenshot` flashes the screen white and degrades drag UX. Switching to native Wayland (`ext-background-effect-v1` / `org_kde_kwin_blur_manager`), native X11 (`_KDE_NET_WM_BLUR_BEHIND_REGION`), and an opt-in GNOME `Shell.BlurEffect` extension gives zero-flash 60fps UX while letting users stay extension-free in Standalone mode | Screenshot fallback — caused GNOME white shutter flashes and jarring hide/show cycles |
| 2 | Cross-platform application stack | Tauri v2 (Rust backend + TypeScript/HTML/CSS frontend) | Took the recommendation — small AppImage (~10–20 MB), low idle RAM (~30–50 MB) for an always-on desktop utility, direct Rust access to OS window/blur APIs, crisp Web UI for sliders and color picker | Electron — large bundle (~90–120 MB) and higher idle RAM; Pure Rust native GUI — slower to craft polished popovers, color pickers, and CJK typography |
| 3 | Settings & options entry | **Updated 2026-12-07:** System tray menu hub (with Texture & Palette submenus) + draggable stay-open floating Settings window; right-click disabled inside the frosted overlay | In-window right-click popovers suffered GNOME Mutter / XWayland focus-stealing & auto-hide races. Moving all controls to the system tray and removing focus-loss auto-hide makes opening, focusing, and tweaking settings completely reliable even while dragging the frosted glass | In-window right-click transient popover — unreliable focus on GNOME Wayland/XWayland |
| 4 | Extra usability features | System tray icon + automatic persistence of window bounds and appearance settings | Took the recommendation — restores position and frost look across restarts, and keeps control accessible when fullscreen or obscured | Multi-instance frosted panes, click-through lock, gesture shortcuts — deferred to keep v1 focused |
| 5 | Interface language | Bilingual Simplified Chinese & English (follows system locale by default, switchable in settings) | Took the recommendation — works naturally on Chinese desktops and for international users with minimal overhead | Chinese only; English only |
| 6 | Linux GNOME 50 blur behavior | **Updated 2026-12-07:** Dual user-selectable modes: **Standalone** (default, zero extensions, flash-free frosted overlay) or **Built-in GNOME Extension** (`frosted-blur@jovijovi`, installed/uninstalled on demand from settings, driving `Shell.BlurEffect` over D-Bus at 60fps) | Gives GNOME 50 users both a zero-intrusion standalone option and true 60fps GPU real-time blur without any screenshot flashing | Screenshot capture fallback — removed due to unacceptable GNOME shutter flash UX |
| 7 | Build & cross-platform packaging | Install Tauri Linux dev deps locally to build & verify Linux AppImage + add GitHub Actions workflow for Linux/macOS/Windows | Took the recommendation — verifies real Linux AppImage locally while automating `.dmg` and `.msi`/`.exe` builds in CI | Local Linux only — no automated macOS/Windows packages; CI-only without local Linux deps — cannot run or verify Linux build locally |

## Defaults filled in by the agent

- **App identity**: Named `Frosted` with bundle identifier `io.github.jovijovi.frosted` — matches the repository name cleanly. Change it in `src-tauri/tauri.conf.json`.
- **Window geometry & chrome**: Default size `420×300`, hard minimum `128×128`, drag anywhere on the surface to move, 8-directional edge/corner resize handles, `12px` rounded corners and hairline glass highlight while windowed, square/borderless when fullscreen — keeps the frameless glass findable on pure light or dark desktops. Change defaults in `src-tauri/src/config.rs` and `src/styles/`.
- **Linux Wayland/XWayland backend selection**: Keep native Wayland when `ext_background_effect_manager_v1` or `org_kde_kwin_blur_manager` is advertised so Frosted binds those Wayland blur protocols directly onto GTK's `wl_surface`; otherwise prefer `GDK_BACKEND=x11` (when `DISPLAY` is available and `GDK_BACKEND` is unset) so docked floating settings windows (`skipTaskbar: false` while open, avoiding Mutter focus-stealing drops) and saved `(x, y)` bounds work reliably.
- **Linux native blur & GNOME extension**: Probe Wayland blur globals and X11 `_NET_WM_CM_S{n}` (`KWin`, `picom`, `compton`) first; on GNOME 45–50 without `ext-background-effect-v1`, default to zero-intrusion Standalone mode while embedding an opt-in GNOME Shell extension (`src-tauri/gnome-extension/`) that drives `Shell.BlurEffect(BACKGROUND)` over D-Bus (`io.github.jovijovi.Frosted.GnomeBlur`).
- **macOS continuous blur**: Drive `CGSSetWindowBackgroundBlurRadius` (0–64 px) after `main_win.show()` (when `NSWindow.windowNumber` is assigned) without stacking fixed `NSVisualEffectView` vibrancy on top, falling back to `Effect::UnderWindowBackground` only if the CoreGraphics call fails.
- **Frontend toolchain**: Vite + TypeScript + vanilla CSS (`pnpm`) — avoids heavy framework runtime overhead for a tiny utility window.
- **Preset palette & built-in textures**: 6 curated glass tints (Ice White, Mist Grey, Deep Smoke, Warm Sand, Glacier Blue, Soft Mint) plus custom HEX/HSL picker, and 12 optical frosted & architectural glass textures (`sandblasted`, `coarse_frost`, `reeded`, `privacy_grid`, `diagonal_weave`, `smooth`, `cathedral`, `raindrop`, `begonia`, `diamond_facet`, `ice_crackle`, `water_ripple`) whose haze diffusion and texture depth respond continuously across `0–100%` Frost Intensity in both native-blur and standalone modes. Texture presets are defined in `src-tauri/src/config.rs` (single Rust source used by `tray.rs`), `src/shared/palette.ts`, and `src/styles/textures.css`.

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
