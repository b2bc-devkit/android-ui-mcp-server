# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | **[中文](README.zh.md)**
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

Android MCP 服务器，通过 ADB 和 UIAutomator2 自动化操作 Android 设备。

它提供 **83 个 MCP 工具**，分为四大类：

| 类别 | 前缀 | 数量 | 描述 |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | 通过 ADB 进行设备通信（shell、安装、截图、logcat、端口转发、WiFi 等） |
| UI | `ui_*` | 32 | 通过 UIAutomator2 进行 UI 自动化（点击、滑动、getTree、OCR、图像匹配、剪贴板等） |
| Playwright | `pw_*` | 28 | 通过 Chrome DevTools Protocol 进行 WebView 自动化（点击、eval、React 树、滚动等） |
| Diagnostics | `diag_*` | 1 | MCP 服务器自我诊断（读取服务器自身的内部日志 —— 与“诊断”面板相同的数据流） |

## 架构

**100% Rust 后端。** 每个工具都实现为一个结构体，实现 `McpTool` trait（见 `crates/mcp-server/src/tools/registry.rs`），遵循约定：**一个结构体 = 一个文件**，文件名 = 工具名（snake_case），例如 `click.rs` → `ui_click`。

```
crates/mcp-server/src/tools/
├── registry.rs           # 所有工具的集中注册
├── adb/                  # 22 个 ADB 工具
├── ui/                   # 32 个 UI 工具
└── pw/                   # 28 个 Playwright/WebView 工具
```

应用程序是一个 **原生 Tauri v2 桌面应用** — 一个单一进程，拥有所有后端状态（MCP 监听器、ADB、模拟器缓存、scrcpy、诊断、工具注册表）。AI 客户端启动一个微小的 `android-mcp-proxy` 二进制文件，将 stdio ↔ 认证的 localhost TCP 桥接到 Tauri 主机。React 前端仅通过 Tauri 的原生 IPC（`invoke` + `Channel<UiEvent>`）与后端通信 — 没有 HTTP 服务器，没有 Socket.IO，没有浏览器 WebSocket。

### 管理 UI 和 i18n

Web 界面（管理面板）位于 `ui/src/`。它是一个由 Tauri 的 WebView 加载的 React 19 前端，通过原生 IPC 与 Rust 后端通信。

```
ui/src/
├── App.tsx               # 根组件 — 连接 hook 和组件
├── nativeClient.ts       # @tauri-apps/api 的单一导入点 (invoke + Channel)
├── types.ts              # 共享类型（Snapshot、ActiveSession、SetupPhase，…）
├── i18n/                 # 国际化（12 种语言）
│   ├── index.ts          #   包聚合器，t()，detectLocale()
│   ├── types.ts          #   Locale、LocaleOption 类型
│   └── ui/               #   UI 字符串（约 430 个键 × 12 种语言，en = 真相来源）
├── hooks/                # React hooks（每个状态/逻辑在单独文件中）
│   └── useUiEvents.ts      #   订阅 Channel<UiEvent> + 间隙检测 → 重新同步
├── components/           # UI 组件（一个文件 = 一个组件）
│   └── LivePreviewSection.tsx # 原生 Channel<Vec<u8>> 实时预览（无 WebSocket）
└── utils/                # 纯辅助函数（无 React 依赖）
```

### Tauri Desktop App

管理面板运行在 **Tauri v2** 桌面应用中。Tauri 应用就是后端 — 它启动 MCP TCP 监听器，拥有所有共享状态（`AppRuntime`），并通过 Tauri 的原生 WebView 提供 React 前端。AI 客户端启动 `android-mcp-proxy`（一个微小的 stdio ↔ TCP 桥接），通过认证的 localhost TCP 连接到 Tauri 应用的 MCP 监听器。详情请参阅 [ARCHITECTURE.md](ARCHITECTURE.md)。

## Tauri Desktop App

管理面板运行在 **Tauri v2** 桌面应用中。Tauri 应用就是后端 — 它启动 MCP TCP 监听器，拥有所有共享状态（`AppRuntime`），并通过 Tauri 的原生 WebView 提供 React 前端。AI 客户端启动 `android-mcp-proxy`（一个微小的 stdio ↔ TCP 桥接），通过认证的 localhost TCP 连接到 Tauri 应用的 MCP 监听器。详情请参阅 [ARCHITECTURE.md](ARCHITECTURE.md)。

## 安装

### macOS（Homebrew）

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # 可选：登录时自动启动
```

该 formula 会将托盘应用 `android-ui-mcp-server` 和 MCP 桥接
`android-mcp-proxy` 安装为独立的通用二进制文件——没有 `.app` bundle。
分发方式刻意避免使用 cask：Homebrew 会将 macOS 隔离属性传播到通过
cask 安装的可执行文件，这会导致未签名二进制文件在被直接启动时挂起
（包括由 AI 客户端启动的 `android-mcp-proxy`）。通过 formula 安装的
二进制文件不会带有隔离属性。如果要从已弃用的 cask 迁移，请先运行
`brew uninstall --cask android-ui-mcp-server`，然后按上述步骤安装
formula。

**本地网络权限。** 无线调试需要访问局域网，而 macOS 会将每个连接（包括应用派生的 ADB 服务器建立的连接）归属于应用的身份。二进制文件将包标识嵌入在可执行文件中，因此首次访问网络时，macOS 可以显示“想要访问您本地网络上的设备”提示。只需批准一次；权限按包标识符记录，包管理器升级后仍然有效。如果提示被忽略或拒绝，配对和连接会以“No route to host”静默失败——请在系统设置 → 隐私与安全性 → 本地网络中重新启用该应用。

### Windows（Scoop）

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

该软件包会将 `android-ui-mcp-server.exe` 和
`android-mcp-proxy.exe` 安装在同一目录，并为托盘应用创建“开始”菜单快捷方式。它需要
WebView2 Runtime；Windows 11 以及大多数已安装最新更新的 Windows 10
系统都已预装该运行时。
首个 MCP 客户端连接会在托盘应用尚未运行时自动启动它；开始菜单快捷方式仅用于手动打开仪表板。
该软件包已被 [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false) 收录。

### Linux （Homebrew）

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # 可选：登录时自动启动
```

同一个 Homebrew formula 同时适用于 macOS 和 Linux。二进制文件链接系统的
GTK/WebKit 库，因此请先用发行版的包管理器安装它们——Debian/Ubuntu：
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`；Fedora：
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`。在 Linux 上，
`brew services` 会注册一个 systemd 用户单元。

## 更新与卸载

应用会通过安装它的包管理器保持自身为最新版本。顶栏会用一个小徽章显示
已安装版本；将鼠标悬停在其上即可查看更新详情。当新版本发布时，应用会在
后台下载并暂存更新，该徽章会变成 **重启以更新** 按钮。

- **macOS/Linux：** 更新检查会刷新 Homebrew tap，并在应用继续运行的同时执行
  `brew upgrade`，因此重启后即可立即使用新版本。
- **Windows：** Scoop 会拒绝升级进程仍在运行的应用，因此升级会在应用
  重启期间由独立的辅助进程完成——更新后的首次启动可能会稍慢一些。

同一个弹层也提供 **卸载**，执行前会先要求确认。应用退出后，一个独立的
辅助进程会将其完全移除：在 macOS 上，它会先停止 Homebrew 服务，使
服务管理器（launchd/systemd）无法在应用退出时将其重新启动，然后卸载 formula；在 Windows 上，
它会等待应用退出，终止残留的 `android-mcp-proxy` 进程，并运行
`scoop uninstall`。在这两种情况下都会移除应用数据目录。其他应用（MCP 客户端）
为 `android-mcp-proxy` 创建的配置项不会被改动，因为这些配置项属于那些应用。

## 持久化 UiAutomator2 服务器

对于每台已连接设备，后端在插桩(instrumentation)下持续运行一个持久化的 [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server)（v10.6.6）。`ui_*` 工具（UI 树、点按/滑动手势、截图）在服务器运行时由其处理，否则透明回退到普通的 `adb shell` 命令。

- 两个服务器 APK 仅从 GitHub Releases 下载一次到 `~/.android-mcp-server/`，按固定的 SHA-256 摘要（与 scrcpy 服务器 JAR 相同方式）校验，仅在缺失或过旧时安装。
- 每台设备的状态（`stopped / installing / starting / running / error / disabled`）、服务器版本和本地转发端口显示在管理 UI 中 —— 位于 **已连接的设备** 头部小部件（ADB 与 scrcpy 小部件旁）以及每个会话的详情中。
- 该功能可在运行时切换（小部件弹层中的全局开关 / 按设备重启），也可在启动时通过 `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1` 禁用。

## 实时预览（scrcpy）

管理 UI 可以使用 scrcpy v3.1 协议镜像设备屏幕：服务器 JAR 按会话推送，通过 ADB reverse 隧道流式传输 H.264（最高 768 px / 30 fps / 4 Mbps），前端用 WebCodecs（`@yume-chan/scrcpy-decoder-webcodecs`）解码。触摸输入通过 scrcpy 控制 socket 回注到设备。每台设备的流式传输状态显示在 **已连接的设备** 头部的 scrcpy 小部件中。

## 构建

所有构建和质量门禁均通过 [Wireit](https://github.com/google/wireit)（Google 的增量构建编排器）连接，采用内容哈希缓存 — 重新运行 `npm run build` 时会跳过任何输入未发生变化的步骤。

```
npm run verify             # 完整验证（Wireit 缓存）：
                            #   质量门禁（build）+ 发布构建（rust、tauri）
npm run build              # 仅质量门禁：
                            #   vite build（UI）+ lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # 仅构建管理 UI 包（vite）
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy（Rust 后端）
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app（Tauri 应用）
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### Rust 质量、性能分析和分析门禁

```
npm run setup:rust-tools   # 跨平台引导 — 安装以下所有工具
                            #（cargo-deny、cargo-machete、cargo-dylint、dylint-link、
                            #  cargo-flamegraph、samply、dylint/miri 的 nightly 工具链）

# 阻断性门禁（由 `npm run build` 通过 Wireit 运行）：
npm run cargo:fmt          # cargo fmt --check（格式化）
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check（安全公告、禁用、许可证、来源）
npm run cargo:machete      # cargo machete（未使用的依赖）

# 仅 nightly 门禁（独立的 rust-analysis.yml CI 工作流）：
npm run cargo:dylint       # 公司自定义 lint（nightly-2026-10-15）
npm run cargo:miri         # 内存安全 / UB 检测（nightly）
npm run cargo:nightly      # 两者：cargo:dylint + cargo:miri（Wireit 缓存）

# 基准测试（按需）：
npm run bench              # criterion CPU 基准测试
npm run bench:callgrind    # gungraun (Callgrind) 指令计数基准测试

# 性能分析（按需）：
npm run profile:flamegraph # CPU 火焰图
npm run profile:samply     # CPU 采样分析器
npm run profile:dhat       # 堆性能分析（feature dhat-heap）
```

## 测试

```
cargo test -p mcp-server    # Rust 单元测试
npm run test:e2e            # build:rust（Wireit）+ Playwright e2e 测试
cargo run -p mcp-server --example uia2_live
                            # 在已连接的设备/模拟器上
                            # 进行 UiAutomator2 实时端到端验证（第一个参数为 serial）
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # 在真实设备上实时验证 Wireless debugging 配对；
                            # 手机上显示六位验证码的配对对话框必须保持打开
```

详情见 [AGENTS.md](AGENTS.md)。

## 安全（Trivy CVE 扫描）

项目使用 [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) 来运行
[Aqua Security 的 Trivy](https://aquasecurity.github.io/trivy/) 漏洞扫描器。
`trivy-scan` 会在首次使用时为你的操作系统/CPU 下载官方 Trivy 二进制文件，校验其 SHA-256
校验和，并将其缓存在你的用户缓存目录中。无需手动安装。

```
npm run trivy:scan  # HIGH/CRITICAL 扫描（表格输出）；通过 trivy.yaml 配置
```

在 CI（`.github/workflows/ci.yml`）中，`test` 作业会运行完整的 Wireit 构建，包括 `trivy:scan` 作为
阻断性门禁，外加 `cargo fmt --check`、`cargo Clippy`、`cargo deny check`、`cargo machete` 和 `cargo test`。
独立的 `security-reports` 作业会生成 JSON + HTML 报告作为产物。

## 库和工具

该项目基于现代的、关注 CPU 的工具链构建。关键库和工具：

| 工具 | 版本 | 作用 |
|------|------|------|
| [Rust](https://www.rust-lang.org/) | stable | 后端（83 个 MCP 工具、Tauri 主机、代理、scrcpy、OCR） |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | 仅前端 UI（React 19 + Ant Design 6） |
| [Vite](https://vitejs.dev/) | 8.x | 管理 UI 打包器 |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | 缓存构建编排器（连接所有 `npm run build` / `verify` 步骤） |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE 扫描（`@b2bc-devkit/trivy-scan` 封装） |
| [Tauri](https://tauri.app/) | 2.x | 管理仪表板的桌面外壳（替代 Electron） |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | 依赖 / 许可证 / 安全审计（Wireit 门禁） |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | 未使用依赖检测（Wireit 门禁） |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | 公司自定义 lint（`tools/dylint/company_lints`，nightly） |
| [cargo miri](https://github.com/rust-lang/miri) | — | `unsafe` 代码的内存安全 / UB 检测（nightly） |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | CPU 基准测试 + 回归检测 |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | 指令计数基准测试（确定性，无噪声） |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | CPU 性能分析（火焰图可视化） |
| [samply](https://github.com/mstange/samply) | 0.13.x | CPU 采样分析器 |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | 堆性能分析 + 分配点分析 |


## 启动 WiFi 设置

- 交互式 WiFi 设置向导可在管理仪表板 UI 中使用(Tauri app)。
- 配对和连接通过向导 UI 执行 — 无需环境变量。

详情见 [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md)。

## 设备选择（`serial`）

在设备上执行命令的工具支持可选的 `serial` 字段。

### 行为

- 如果你提供 `serial` → 命令针对指定设备，
- 如果你省略 `serial` 且恰好有 1 个 `device` → 服务器自动选择它，
- 如果你省略 `serial` 且有超过 1 个 `device` → 服务器返回一个清晰的错误，包含序列号列表和示例。

示例错误：

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

通过 `run-as` 在应用程序的 UID 上下文中运行命令。

### 参数

- `packageName`（必需）— 例如 `com.example.myapp`
- `command`（必需）— 在 `run-as` 下执行的 shell 命令
- `serial`（可选）— 目标设备

### 使用示例

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
}
```

### `run-as` 要求

- 应用必须已安装，
- 应用必须支持 `run-as`（可调试），
- 命令通过 `sh -c` 执行（支持重定向、`;`、`|` 等）。

## WebView 和 Playwright/React 工具（`pw_*`）

WebView 的 Playwright/React 工具基于活动的 CDP 连接运行。

### 连接处理

- 如果没有活动连接且恰好检测到 **1** 个 WebView → 自动建立连接，
- 如果检测到**超过 1 个** WebView → 你必须指定 `packageName`（适用于所有 `pw_*` 工具，例如 `pw_getReactTree`、`pw_click`）或手动使用 `ui_webview` 的 `connect` 命令，
- 如果未检测到 WebView → 确保 WebView 屏幕可见且 `webContentsDebuggingEnabled=true`。

### 并行 `pw_*` 调用

- `pw_*` 请求按控制器会话串行化，以避免并行调用时的 RPC 竞争（例如 `pw_eval` + `pw_getReactTree`）。

### 冒烟测试场景（WebView + `pw_*`）

以下序列可让你快速验证 CDP 通道和 `pw_*` 工具是否正常工作。

1) 列出可用的 WebView

```json
{
	"command": "list"
}
```

2)（可选）当存在多个 WebView 时显式连接

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) WebView 中的简单 JS 测试

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) React 树测试

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

注意：`pw_getReactTree` 现在具有快速预检。当当前 WebView 没有 React hook（`__REACT_DEVTOOLS_GLOBAL_HOOK__`）时，工具会立即返回空结构和 `warning`，而不是等待完整的 RPC 超时。

预期结果：
- 没有 `Not connected to any WebView` 错误，
- `pw_eval` 返回正确响应，
- 返回树（如果屏幕不是 React 应用，则返回受控消息）。

连接失败时，响应现在包含：
- `error`，包含具体原因（`Reason: ...`），
- `details`（包括 `packageName`、`socketName`、诊断提示）。

## 工具文档

每个工具的详细文档（参数、示例）在编译时直接嵌入到二进制文件中（`src-tauri/src/embedded.rs` 中的 `include_dir!` / `include_str!`）。源文件位于 `docs/tools/`，有 12 种语言版本：

- `docs/tools/en/` — English (source of truth, fallback)
- `docs/tools/ar/` — Arabic
- `docs/tools/de/` — German
- `docs/tools/es/` — Spanish
- `docs/tools/fr/` — French
- `docs/tools/hi/` — Hindi
- `docs/tools/ja/` — Japanese
- `docs/tools/ko/` — Korean
- `docs/tools/pl/` — Polish
- `docs/tools/pt/` — Portuguese
- `docs/tools/ru/` — Russian
- `docs/tools/zh/` — Chinese

当本地化文档不可用时，工具会自动回退到英文。

## CI

`.github/workflows/ci.yml` 会在针对 `main` 的 push/PR 时运行（按路径过滤），也可以手动触发：
- **`test` 作业** — `ubuntu-latest`：`npm ci`、`npm run build`（Wireit 质量门禁）、`cargo fmt --check`、`cargo clippy`、`cargo deny check`、`cargo machete`，以及一次经过插桩的 `cargo nextest` 运行，同时用于测试门禁和 100% 行覆盖率门禁；`macos-latest` 会在版本标签构建中加入矩阵
- **`test-windows` 作业** — `windows-2025-vs2026`：相同的门禁；当代码差异不会影响 Windows 时跳过（即没有 `src-tauri/`、Cargo 或工作流变更）
- **`security-reports` 作业** — `ubuntu-latest`：阻断性 Trivy CVE 门禁，并生成 JSON + HTML 报告作为构件

任一资源密集型作业失败都会取消整个运行，使其他并行作业立即停止，而不是继续浪费数分钟的运行时间。
