<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="88" height="88" alt="Frosted 应用图标" />

<h1>Frosted</h1>

<p>
  <strong>一款轻量、跨平台的无边框桌面磨砂玻璃遮挡工具，融合原生实时背景模糊与 12 种建筑级玻璃材质。</strong>
</p>

<p>
  <a href="https://v2.tauri.app/"><img src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" /></a>
  <img src="https://img.shields.io/badge/Rust-2021-DEA584?style=flat-square&logo=rust&logoColor=1E293B" alt="Rust 2021" />
  <img src="https://img.shields.io/badge/TypeScript-5.9-3178C6?style=flat-square&logo=typescript&logoColor=white" alt="TypeScript" />
  <img src="https://img.shields.io/badge/Platform-Linux%20%C2%B7%20macOS%20%C2%B7%20Windows-475569?style=flat-square" alt="支持平台：Linux、macOS、Windows" />
  <a href="./LICENSE"><img src="https://img.shields.io/badge/License-MIT-10B981?style=flat-square" alt="MIT 开源协议" /></a>
</p>

<p>
  <a href="./README.md">English</a> · <strong>简体中文</strong>
</p>

<p>
  <a href="#核心特性">核心特性</a> ·
  <a href="#内置玻璃材质">玻璃材质</a> ·
  <a href="#基本原理">基本原理</a> ·
  <a href="#使用方式与快捷键">使用方式</a> ·
  <a href="#ai-agent-与命令行控制">AI 与命令行</a> ·
  <a href="#开发与构建">开发与构建</a> ·
  <a href="#开源协议">开源协议</a>
</p>

</div>

---

## 为什么做 Frosted？

无论是在屏幕共享、录屏演示时遮挡敏感窗口，还是在开放办公环境中保护隐私、屏蔽多余视觉干扰，**Frosted** 都能在桌面任意区域（或全屏）覆上一块干净、可自由缩放的磨砂玻璃。

项目基于 **Tauri v2**（Rust + TypeScript + 原生 CSS）打造，告别沉重的桌面运行时与容易闪屏的截屏伪模糊方案，将系统合成器底层实时 GPU 模糊与前景多层光学材质渲染自然结合。

## 核心特性

- **无边框自由布局** — 窗口任意位置按住左键即可拖动，支持 8 方向贴边与边角自由缩放（最小尺寸 `128×128`），支持无边框全屏遮挡（`F11` 切换 / `Esc` 退出）。磨砂玻璃表面保持纯粹，不再弹出窗口内右键菜单。
- **托盘集中控制与常驻设置面板** — 所有快捷操作收敛于系统托盘图标（直接切换纹理、调色盘、置顶、全屏、恢复默认外观）；点击 **打开设置面板…** 可唤出可拖动、不因失焦闪退的独立悬浮设置窗，流畅微调每一项参数。
- **12 种内置建筑级玻璃材质** — 内置细砂磨砂、长虹竖纹、大教堂玻璃、复古海棠压花、冰裂纹、水波纹等 12 种写实玻璃效果，设置面板提供实时微缩样片预览。
- **精选调色盘与自定义配色** — 内置 6 款光学玻璃预设色（*冰白*、*雾灰*、*深烟*、*暖米*、*冰蓝*、*薄荷*）及内联 **HSL / HEX** 调色器，根据色值相对亮度自动切换浅色 / 深色光学高光校准。
- **零闪屏跨平台原生背景模糊** — 原生对接 **macOS**、**Windows**、**Linux Wayland**、**Linux X11** 与 **GNOME 45–50**（支持零扩展的独立模式，也支持一键安装内置伴生扩展开启 60fps 实时 GPU 模糊）。
- **状态自动持久化与中英双语** — 通过原子写入自动记忆窗口坐标、尺寸、全屏状态、材质、配色、不透明度与磨砂强度；默认跟随系统语言，并可在简体中文与英文之间自由切换。
- **AI Agent 与命令行控制** — 内置纯本机 IPC 控制面、`frosted ctl` 命令行子命令与标准 stdio **MCP Server**（`frosted mcp`），支持 AI Agent 或本地脚本实时控制显隐、多屏语义停靠与玻璃材质外观。

## 内置玻璃材质

全部 12 种材质均以纯 CSS 与内联 SVG 实现，无需任何外部贴图资源；在 `0–100%` **磨砂强度** 与浅色 / 深色基调下均可呈现连贯细腻的光学质感。

| 效果预览 | 材质名称 | 光学视觉特征 |
| :---: | :--- | :--- |
| <img src="docs/assets/textures/sandblasted.webp" width="128" height="67" alt="细砂磨砂效果预览" /> | **细砂磨砂** | 细腻均匀的酸蚀微砂颗粒，适合日常轻度到重度隐私遮挡 |
| <img src="docs/assets/textures/coarse_frost.webp" width="128" height="67" alt="粗砂冰雾效果预览" /> | **粗砂冰雾** | 粗颗粒结晶冰雾散射，具备更强颗粒感与厚实遮蔽效果 |
| <img src="docs/assets/textures/reeded.webp" width="128" height="67" alt="长虹竖纹效果预览" /> | **长虹竖纹** | 经典建筑竖向肋条压花，自带纵向柱面高光与柔和折射感 |
| <img src="docs/assets/textures/privacy_grid.webp" width="128" height="67" alt="方格压花效果预览" /> | **方格压花** | 立体方格玻璃砖压纹，有效打散底层文字轮廓 |
| <img src="docs/assets/textures/diagonal_weave.webp" width="128" height="67" alt="斜纹压花效果预览" /> | **斜纹压花** | 45° 交叉菱格缎面斜纹，兼具秩序感与细腻斜角反光 |
| <img src="docs/assets/textures/smooth.webp" width="128" height="67" alt="纯净雾面效果预览" /> | **纯净雾面** | 极简均匀高斯雾化，无额外肌理干扰，画面最纯粹 |
| <img src="docs/assets/textures/cathedral.webp" width="128" height="67" alt="大教堂玻璃效果预览" /> | **大教堂玻璃** | 基于双角度 SVG Alpha 镜面光照生成的有机锤纹浮雕肌理 |
| <img src="docs/assets/textures/raindrop.webp" width="128" height="67" alt="雨滴玻璃效果预览" /> | **雨滴玻璃** | 纵向雨痕流挂压纹，营造窗面雨滴滑落的立体光影 |
| <img src="docs/assets/textures/begonia.webp" width="128" height="67" alt="海棠压花效果预览" /> | **海棠压花** | 经典复古海棠花压花玻璃，兼具装饰美感与强遮蔽性 |
| <img src="docs/assets/textures/diamond_facet.webp" width="128" height="67" alt="钻石棱镜效果预览" /> | **钻石棱镜** | 几何三角切面棱镜排布，呈现清脆利落的多面折光 |
| <img src="docs/assets/textures/ice_crackle.webp" width="128" height="67" alt="冰裂纹玻璃效果预览" /> | **冰裂纹玻璃** | 无缝周期性 Voronoi 多边形裂纹，还原冰裂玻璃碎面光泽 |
| <img src="docs/assets/textures/water_ripple.webp" width="128" height="67" alt="水波纹玻璃效果预览" /> | **水波纹玻璃** | 周期性正弦流动波纹脊线，赋予玻璃柔和灵动的起伏感 |

## 基本原理

Frosted 在不同桌面平台上实现真实磨砂质感的核心是 **双通道光学架构（Dual-Pass Optical Architecture）**：底层由操作系统合成器执行 **窗口背后 GPU 实时模糊（Pass 1）**，上层由透明 WebView 叠加 **四层前景光学表面引擎（Pass 2）**。

```mermaid
flowchart TB
    subgraph Control["控制与状态持久层 (Rust 核心)"]
        TRAY["系统托盘菜单与悬浮设置窗"] --> STATE["AppState 与原子写入 settings.json"]
    end

    subgraph Pass1["Pass 1 · 系统合成器窗口背后模糊 (GPU)"]
        BG["底层桌面与应用窗口"] --> DISPATCH{"跨平台与会话策略分发"}
        DISPATCH --> MAC["macOS · CGSSetWindowBackgroundBlurRadius"]
        DISPATCH --> WIN["Windows · DWM Blur / Acrylic"]
        DISPATCH --> WL["Linux Wayland · ext-background-effect-v1 / KWin"]
        DISPATCH --> X11["Linux X11 · _KDE_NET_WM_BLUR_BEHIND_REGION"]
        DISPATCH --> GNOME["GNOME 45–50 · 独立模式 或 Shell.BlurEffect v2"]
    end

    subgraph Pass2["Pass 2 · 前景四层光学表面 (WebView)"]
        L1["1. #tint-layer · 玻璃基色与自适应雾幕"] --> L2["2. #haze-layer · 环境乳白光漫反射"]
        L2 --> L3["3. #texture-layer · 12 种 CSS/SVG 玻璃肌理"]
        L3 --> L4["4. #rim-layer · 双对比度光学倒角细边"]
    end

    STATE -->|"下发原生模糊半径与色调"| DISPATCH
    STATE -->|"frosted://settings-changed 事件"| L1
    MAC --> L1
    WIN --> L1
    WL --> L1
    X11 --> L1
    GNOME --> L1
    L4 --> FINAL["最终呈现的无边框磨砂玻璃窗口"]
```

### 1. 底层通道：系统合成器窗口背后模糊（Pass 1）

传统桌面遮挡工具常采用“定时截取屏幕再模糊”的折中方案，不仅 CPU 开销高、画面滞后，在 GNOME 等桌面上还会触发刺眼的截屏白光闪烁。Frosted 彻底摒弃截屏方案，直接将背景模糊交由各平台合成器原生完成：

| 平台 / 桌面会话 | 底层模糊机制 | 强度映射范围 | 实现说明 |
| :--- | :--- | :--- | :--- |
| **macOS 11+** | CoreGraphics `CGSSetWindowBackgroundBlurRadius` | `0–64 px` 连续高斯半径 | 若私有 API 不可用，自动回退至 `NSVisualEffectView`（`UnderWindowBackground`） |
| **Windows 10 / 11** | DWM `Effect::Blur` / `Effect::Acrylic` | `1–35%` Blur · `36–100%` Acrylic | 动态计算 RGBA 色调透明度并融合进系统亚克力材质 |
| **Linux · 现代 Wayland** | `ext-background-effect-v1`（GNOME 51+ / KWin 6.5+ / Niri / COSMIC）与 `org_kde_kwin_blur_manager`（KDE 5/6） | 合成器原生背景模糊区域 | 直接绑定至 GTK 底层 `wl_surface`，并对代理对象进行缓存与隐藏回收 |
| **Linux · X11** | `_KDE_NET_WM_BLUR_BEHIND_REGION` | 合成器原生背景模糊区域 | 自动检测 `_NET_WM_CM_S{n}` 合成器（`KWin`、`picom`、`compton`） |
| **Linux · GNOME 45–50** | **独立模式**（默认）或 **内置伴生扩展 v2**（`Shell.BlurEffect`） | `0–120` 实时 GPU 模糊半径（经 D-Bus 控制） | 可在设置面板随时切换；独立模式零扩展、零后台 D-Bus 开销 |

> [!TIP]
> **GNOME 45–50 用户提示**：Frosted 默认以 **独立模式** 运行（无需安装任何扩展，也可与 *Blur My Shell* 兼容）。如需体验 60fps 实时 GPU 背景模糊，可从系统托盘打开 **设置面板**，一键安装或卸载内置伴生扩展（`frosted-blur@jovijovi`，安装于 `~/.local/share/gnome-shell/extensions/frosted-blur@jovijovi/`；GNOME Wayland 会话下首次安装或更新扩展后需注销重新登录一次生效）。

### 2. 上层通道：前景四层光学表面引擎（Pass 2）

现实中的磨砂与压花玻璃并不只是单纯的“高斯模糊”，它还包含玻璃本体着色、内部漫射乳光、表面浮雕肌理以及边缘倒角折光。在透明无边框 WebView 中，`computeGlassVisuals()`（`src/shared/palette.ts`）实时协同驱动四层光学叠层：

1. **`#tint-layer`（基色与雾幕层）** — 承载用户选择的玻璃基色与不透明度（`5–100%`）。开启系统原生模糊时，透明度与滑块 1:1 对应；处于无合成器模糊的独立模式时，**磨砂强度** 会平滑叠加一层自适应隐私雾幕，同时不会压低 `96–100%` 高不透明度的实色遮挡能力。
2. **`#haze-layer`（内部漫射光晕层）** — 通过多角度径向与斜向渐变模拟玻璃内部乳白色散射，依据基色相对亮度（`< 0.45`）自动在浅色与深色校准方案间切换。
3. **`#texture-layer`（建筑玻璃肌理层）** — 叠加所选玻璃纹理（基于纯 CSS 渐变、SVG `<feSpecularLighting>` Alpha 通道法线光照、周期性 Voronoi 裂纹及三次贝塞尔水波），通过缓出曲线（`blurRatio ** 0.55`）平滑调节显色深度，杜绝 `0% → 1%` 突兀跳变。
4. **`#rim-layer`（双对比度边缘层）** — 以内嵌双线框（`1px` 外侧微暗边 + `2px` 内侧高光边）勾勒玻璃倒角，使无边框窗口无论停留在纯白还是纯黑背景上都清晰可辨；进入全屏模式后自动隐去边框。

### 3. 工程细节深潜

<details>
<summary><strong>GNOME 伴生扩展 v2 如何彻底消除底层窗口“浅边框残影”</strong></summary>

<br />

在 GNOME 45–50 下，Mutter 的 `Shell.BlurEffect(BACKGROUND)` 在对窗口背后帧缓冲采样模糊（`clutter_blit_node_new`）时，会受限于当前帧的局部脏区域裁剪（partial damage clip）。当被遮挡的底层应用发生局部刷新（例如光标闪烁、按钮悬停边框、局部画面变动）时，高斯卷积核在采样该小块脏区边缘时会混入未重绘的旧像素，肉眼会在磨砂玻璃上看到淡淡的底层窗口轮廓残影（而整帧截屏往往因为无局部裁剪反而截不出来）。

Frosted 内置的 **v2 伴生扩展**（`src-tauri/gnome-extension/extension.js`）在合成器层根治了这一问题：
- 仅在模糊开启（`radius > 0`）且存在活跃 Frosted 窗口时，监听窗口 Actor 活动（`damaged`、几何位置与可见性）以及 `global.display` 的焦点与叠放次序事件，并按 Frosted 窗口外扩模糊半径后的矩形范围过滤重叠窗口。
- 当重叠区域内的底层窗口发生局部重绘时，扩展同步调用 `effect.queue_repaint()`（并借助 `stage::after-update` 每帧合并一次），促使 Mutter 在模糊采样前将重绘区域扩展为完整的磨砂背景矩形，彻底消除浅边框残影。
- 当切换回独立模式、关闭模糊或关闭/销毁 Frosted 窗口 Actor 时，所有活动监听器自动解绑，确保空闲状态零额外开销。

</details>

<details>
<summary><strong>Linux 下 Wayland 与 XWayland 后端的自动选择策略</strong></summary>

<br />

应用启动时（由 `src-tauri/src/backdrop/linux.rs` 的 `prepare_display_backend` 经 `wayland.rs` 探测并调用 `policy.rs` 决策），Frosted 会在初始化 GTK 之前探测当前会话能力：
- 若用户手动指定了 `GDK_BACKEND` 环境变量，则始终尊重用户设置。
- 若当前 Wayland 合成器已声明支持 `ext-background-effect-v1` 或 `org_kde_kwin_blur_manager`，则保持 **原生 Wayland** 运行，以便直接将模糊协议绑定到 GTK 的 `wl_surface`。
- 否则（例如尚未内置 `ext-background-effect-v1` 的 GNOME 45–50），在存在 `DISPLAY` 时优先采用 **XWayland**（`GDK_BACKEND=x11`），确保已保存的窗口 `(x, y)` 坐标能精准还原，且悬浮设置面板可稳定停靠在磨砂窗旁。

</details>

<details>
<summary><strong>为什么放弃窗口内右键菜单，改为托盘入口 + 独立常驻设置窗</strong></summary>

<br />

在无边框透明窗口内直接弹出临时右键面板，容易在 Wayland / XWayland 窗口管理器下触发焦点抢占与误失焦自动关闭的问题。将全部操作移至原生系统托盘，并把 **设置面板** 设计为独立、可拖动、不随失焦关闭的常驻窗口（打开期间 `skipTaskbar: false`，通过 `×` 或 `Esc` 主动关闭），既保持了磨砂玻璃表面的绝对纯粹，也保证了随时拖动、缩放和调参的稳定体验。

</details>

## 使用方式与快捷键

| 操作目标 | 交互方式 |
| :--- | :--- |
| **移动磨砂窗** | 在玻璃表面任意位置按住鼠标左键拖动 |
| **调整窗口尺寸** | 拖动四条边或四个边角（支持 8 方向缩放，最小 `128×128`） |
| **切换全屏遮挡** | 按下 `F11`（或在托盘菜单中点击 **全屏遮挡**） |
| **退出全屏** | 按下 `Esc` |
| **快速切换材质 / 配色** | 点击 **系统托盘图标** → **磨砂纹理 ▸** 或 **磨砂调色盘 ▸** |
| **精细调节参数** | 点击 **系统托盘图标** → **打开设置面板…** |
| **重置外观（保留窗口位置尺寸）** | **系统托盘图标** → **恢复默认外观** |

### 配置文件路径

所有设置均以原子写入方式（临时文件 + `rename`）自动持久化；合法的手动编辑会在加载时自动校验规范化，若 JSON 格式损坏则安全回退至默认值：

| 操作系统 | 配置文件位置 |
| :--- | :--- |
| **Linux** | `~/.config/io.github.jovijovi.frosted/settings.json` |
| **macOS** | `~/Library/Application Support/io.github.jovijovi.frosted/settings.json` |
| **Windows** | `%APPDATA%\io.github.jovijovi.frosted\settings.json` |

## AI Agent 与命令行控制

同一份 `frosted` 可执行文件（含单文件 Linux AppImage）内置了纯本机控制面（Linux / macOS 使用 `0600` 权限 Unix Domain Socket，Windows 使用带会话随机 Token 鉴权的 `127.0.0.1` 回环端口）。重复启动 `frosted` 时会自动唤醒已有磨砂窗，不再多开冲突实例。

### MCP Server（AI Agent 原生接入）

在任意支持 MCP 的客户端（Antigravity、Claude Desktop、Cursor、Claude Code 等）中直接配置 `frosted mcp`（支持 AppImage 路径或软链接）：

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

| MCP 工具名 | 功能说明 |
| :--- | :--- |
| `frosted_get_state` | 读取运行状态、显隐、外观参数、底层模糊策略、显示器列表与内置材质/调色盘预设 |
| `frosted_set_visibility` | 控制显示、隐藏或切换显隐（`show` / `toggle` 默认在未运行时自动拉起 Frosted） |
| `frosted_set_appearance` | 实时调整 `texture`（12 种预设）、`blur_strength`、`opacity`、`tint_hex`、`always_on_top`、`fullscreen` 或 `language` |
| `frosted_set_bounds` | 支持按显示器语义对齐（`monitor` + `align`，如 `right_half`、`bottom_right`、`center`、`full`）或精确坐标缩放 |
| `frosted_reset_appearance` | 恢复默认外观（保留当前窗口位置与尺寸） |
| `frosted_quit` | 保存配置并退出正在运行的 Frosted 实例 |

> [!NOTE]
> 出于最小权限边界考虑，GNOME 伴生扩展的安装与卸载仅限人工在设置面板中操作，不会向 MCP 或 CLI 暴露。

### 命令行子命令（`frosted ctl`）

```bash
# 查看运行状态与多屏信息（所有子命令均支持 --json 输出）
frosted ctl status --json
frosted ctl monitors

# 唤起磨砂窗、贴靠 0 号显示器右半屏，并切换为深色大教堂玻璃
frosted ctl show
frosted ctl bounds --monitor 0 --align right-half
frosted ctl set --texture cathedral --blur 80 --opacity 60 --tint "#1E293B"

# 临时隐藏或优雅退出
frosted ctl hide
frosted ctl quit
```

## 开发与构建

### 环境要求

- **Node.js** 20+（CI 使用 Node 22）与 **pnpm** 10+
- **Rust** 稳定版工具链（`cargo`、`rustc`）

<details>
<summary><strong>Linux（Ubuntu / Debian）系统构建依赖</strong></summary>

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

### 本地运行与测试

```bash
# 安装前端依赖
pnpm install

# 前端类型检查、单元测试与生产打包
pnpm typecheck
pnpm test
pnpm build

# Rust 后端单元测试
cargo test --manifest-path src-tauri/Cargo.toml

# 启动本地开发调试模式
pnpm tauri dev
```

### 打包发布产物

```bash
# Linux AppImage
pnpm tauri build --bundles appimage

# macOS (.dmg)
pnpm tauri build --bundles dmg

# Windows (.exe NSIS 与 .msi)
pnpm tauri build --bundles nsis,msi
```

项目已在 [`.github/workflows/build.yml`](./.github/workflows/build.yml) 中配置全平台自动化检查与构建流程，覆盖 **Linux AppImage**、**macOS Universal `.dmg`** 与 **Windows `.exe` / `.msi`**。

### 版本号管理与发版流程（`x.y.z.build`）

Frosted 采用四段版本号（`主版本.次版本.修订号.构建号`），以根目录 [`VERSION`](./VERSION) 为单一真相源。`scripts/version.py` 会自动将 3 段 SemVer（`x.y.z`）同步到 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 与 `src-tauri/tauri.conf.json`，同时把 `build` 写入 macOS `bundleVersion`、把完整四段 `x.y.z.build` 写入 Windows MSI `wix.version`；编译期则由 `src-tauri/build.rs` 注入 `FROSTED_FULL_VERSION`，使 `frosted --version` 与 `frosted mcp` 对外展示完整四段号。

```bash
# 按需升级 build / patch / minor / major（build 全局递增 +1，支持 --build N 覆盖）
pnpm version:bump build      # 例如 0.1.0.0 -> 0.1.0.1
pnpm version:bump patch      # 例如 0.1.0.1 -> 0.1.1.2
pnpm version:bump minor      # 例如 0.1.1.2 -> 0.2.0.3

# 从 VERSION 重新同步全部清单，或校验一致性
pnpm version:sync
pnpm version:check

# 升版 PR 合入 main 后，创建并推送 vX.Y.Z.BUILD 标签
# 自动触发三平台构建、按四段号规范重命名安装包并创建 Draft GitHub Release
pnpm release:tag --push
```

## 目录结构

```text
frosted/
├── src/                        # 前端 TypeScript 与 CSS/SVG 光学引擎
│   ├── main.ts                 # 无边框磨砂玻璃主窗口逻辑
│   ├── settings.ts             # 独立常驻悬浮设置面板
│   ├── shared/                 # 色彩计算、光学参数模型与中英双语词典
│   └── styles/                 # 多层玻璃外观样式与 12 种建筑玻璃纹理
├── src-tauri/
│   ├── src/
│   │   ├── backdrop/           # macOS、Windows、Wayland、X11 与 GNOME 模糊分发引擎
│   │   ├── control/            # 本机 IPC 控制面、`frosted ctl` CLI 与 `frosted mcp` 服务
│   │   ├── config.rs           # AppSettings、FrostTexture 预设与原子持久化存储
│   │   └── tray.rs             # 中英双语系统托盘菜单与子菜单
│   └── gnome-extension/        # 内置 GNOME 45–50 伴生扩展源码（v2）
├── scripts/                    # 四段版本号同步/升版脚本（`version.py`）与单元测试
├── VERSION                     # `x.y.z.build` 版本号单一真相源
└── docs/
    ├── assets/                 # 玻璃材质预览缩略图
    └── decisions/              # 架构决策记录（ADR）
```

## 架构决策记录

关于跨平台技术选型、权衡与演进细节，请参阅 [docs/decisions/2026-12-04-frosted-architecture.md](./docs/decisions/2026-12-04-frosted-architecture.md)。

## 开源协议

Copyright © 2026 [jovijovi](https://github.com/jovijovi).

本项目基于 **MIT License** 开源，完整协议条款请参阅 [LICENSE](./LICENSE)。
