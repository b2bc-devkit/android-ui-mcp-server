# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | **[中文](README.zh.md)**
<!-- LANG_NAV_END -->

Android MCP 服务器，通过 ADB 和 UIAutomator2 自动化操作 Android 设备。

它提供 **82 个 MCP 工具**，分为三大类：

| 类别 | 前缀 | 数量 | 描述 |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | 通过 ADB 进行设备通信（shell、安装、截图、logcat、端口转发、WiFi 等） |
| UI | `ui_*` | 32 | 通过 UIAutomator2 进行 UI 自动化（点击、滑动、getTree、OCR、图像匹配、剪贴板等） |
| Playwright | `pw_*` | 28 | 通过 Chrome DevTools Protocol 进行 WebView 自动化（点击、eval、React 树、滚动等） |

## 架构

每个工具都实现为一个类，实现 `McpTool` 接口（见 `src/tools/McpTool.ts`），遵循类似 Java 的约定：**一个类 = 一个文件**，文件名 = 类名（PascalCase），例如 `DevicesTool.ts` → `adb_devices`。

```
src/tools/
├── McpTool.ts            # 通用接口
├── registry.ts           # 所有工具的集中注册
├── invocationContext.ts  # 用于日志的 AsyncLocalStorage 上下文
├── toolProgress.ts       # 进度报告
├── adb/                  # 22 个 ADB 工具
├── ui/                   # 32 个 UI 工具
└── pw/                   # 28 个 Playwright/WebView 工具
```

### 管理 UI 和 i18n

Web 界面（管理面板）位于 `ui/src/`。它已基于模块化的 React 19 架构重建——每个组件、hook 和 util 都是带有 JSDoc 的独立文件。

```
ui/src/
├── App.tsx               # 根组件 — 连接 hook 和组件（约 600 行）
├── types.ts              # 共享类型（Snapshot、ActiveSession、SetupPhase，…）
├── i18n/                 # 国际化（12 种语言）
│   ├── index.ts          #   包聚合器，t()，detectLocale()
│   ├── types.ts          #   Locale、LocaleOption 类型
│   └── ui/               #   UI 字符串（约 160 个键 × 12 种语言，en = 真相来源）
├── hooks/                # React hooks（每个状态/逻辑在单独文件中）
│   ├── useSocket.ts      #   Socket.io 连接 + diagnostic-snapshot/log 事件
│   ├── useBootstrap.ts   #   初始 /bootstrap 获取（TanStack Query）
│   ├── useWizard.ts      #   向导状态 + API 处理程序（transport、pairing、connect）
│   ├── useSessions.ts    #   会话管理（断开、重连、快速重连）
│   ├── useConsole.ts     #   控制台自动滚动 + SimpleBar 引用
│   ├── useConnectLookup.ts # 连接查找信息提示淡入淡出动画
│   └── useTools.ts       #   工具展开 + MD 文档获取
├── components/           # UI 组件（一个文件 = 一个组件）
│   ├── Header.tsx        #   页头（logo、ADB、语言、主题、置顶）
│   ├── InfoSection.tsx   #   状态/信息横幅
│   ├── SessionsList.tsx  #   活动会话 + 快速重连
│   ├── Wizard.tsx        #   4 步配对向导（USB/WiFi/QR/手动/连接）
│   ├── AgentsList.tsx    #   带徽章的 AI 代理
│   ├── ToolProgress.tsx  #   带进度条的调用历史
│   ├── ToolsList.tsx     #   带 MD 文档和历史的工具列表
│   └── Diagnostics.tsx   #   诊断面板（控制台、阶段、socket、日志）
└── utils/                # 纯辅助函数（无 React 依赖）
    ├── sessionHelpers.ts #   dedupeSessions、normalizeSnapshot、getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs、translateUiLogMessage、isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate、formatJson、escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay、getSocketDisplay、logBadgeColor，…
```

英文包（`i18n/ui/en.ts`）是 UI 键的真相来源——其他语言在运行时从 `en` 继承缺失的键。键是类型安全的（`UiStrings = typeof en`），因此键中的拼写错误会在编译时被 `tsc` 捕获。

### Electron

管理面板运行在专用的 **Electron** 应用（v43）中，而不是系统默认浏览器。MCP 服务器是主进程——启动并选择 HTTP 端口后，它会以分离子进程（`stdio: 'ignore'`）方式生成 Electron 进程，该进程从临时文件读取端口并加载 `http://127.0.0.1:{port}/`。这使服务器的 stdio 保持与 AI 代理（MCP 协议）连接，同时 Electron 作为 UI 窗口独立运行。

当 Electron 不可用时（例如 CI、无头环境），服务器会自动打开默认浏览器作为后备方案。

```
electron/
└── launcher.cjs        # Electron 主进程 — 唯一入口点，启动服务器 + 打开仪表板
```

## 构建

```
npm run build         # vite build（UI）+ tsc（服务器）+ knip + trivy:scan（阻断性关卡）
npm run build:ui      # 仅构建管理 UI 包
npm run build:full    # build（与 build 相同，为向后兼容保留）
npm run knip          # 独立死代码扫描（knip）
npm run dev           # 以开发模式运行服务器（tsx，自动生成 Electron）
npm start             # 运行编译后的服务器（node dist/index.js，自动生成 Electron）
npm run electron      # 独立运行 Electron（连接到已运行的服务器）
```

## 测试

```
npm test             # 完整套件（vitest run）；没有 MCP_TEST_SERIAL 时跳过 e2e
npm run test:watch   # 监视模式
npm run test:coverage
npm run test:emulator  # 启动 AVD 模拟器并运行完整测试（e2e + 测试代理）
npm run test:device    # 选择真实设备并运行完整测试
```

详情见 [AGENTS.md](AGENTS.md)。

## 安全（Trivy CVE 扫描）

项目使用 [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) 来运行 [Aqua Security 的 Trivy](https://aquasecurity.github.io/trivy/) 漏洞扫描器。`trivy-scan` 会在首次使用时为你的操作系统/CPU 下载官方 Trivy 二进制文件，校验其 SHA-256 校验和，并将其缓存在你的用户缓存目录中。无需手动安装。

只有一个 `npm run trivy:scan` 任务，通过 `trivy.yaml` 配置。

```
npm run trivy:scan  # HIGH/CRITICAL 扫描（表格输出）; 通过 trivy.yaml 配置
```

在 CI（`.github/workflows/ci.yml`）中，`test` 作业会运行完整的 Wireit 构建，包括 `trivy:scan` 作为阻断性关卡，而独立的 `security-reports` 作业会生成 JSON + HTML 报告作为产物。

## 死代码分析（Knip）

项目使用 [Knip](https://knip.dev/) 检测未使用的文件、导出、依赖和类型。
Knip 是 `npm run build` 中的**阻断性步骤**（在 `tsc` 之后），因此任何死代码都会导致构建失败，无论是在本地还是在 CI 中。

```
npm run knip              # 独立扫描（发现问题时退出码为 1）
npx knip --no-exit-code   # 报告但不返回退出码
```

配置位于 `knip.json`。入口点：`scripts/*.mjs`、`ui/src/App.tsx`、`tests/**/*.test.ts`
（knip 从 `package.json`/`tsconfig.json` 自动检测 `src/index.ts` 和 `ui/src/main.tsx`）。

## 库和工具

该项目基于现代的、CPU 敏感的工具链构建。关键库和工具：

| 工具 | 版本 | 作用 |
|------|------|------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | 类型安全的服务器 + UI（严格模式） |
| [Vite](https://vitejs.dev/) | 8.x | 管理面板打包器（React 19 + Ant Design 6） |
| [Vitest](https://vitest.dev/) | 4.x | 测试运行器（单元 + 契约 + e2e） |
| [Biome](https://biomejs.dev/) | 2.x | Lint + 格式化（替代 ESLint/Prettier，`all` 规则 + nursery） |
| [Knip](https://knip.dev/) | 6.x | 死代码分析（阻塞性构建步骤） |
| [Wireit](https://github.com/google/wireit) | 0.14.x | 缓存构建编排器（连接 `npm run build` 步骤） |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE 扫描（`@b2bc-devkit/trivy-scan` 封装） |
| [Electron](https://www.electronjs.org/) | 43.x | 管理面板的桌面外壳 |

所有构建步骤（`tsc`、`vite`、`knip`、`biome:check`、`trivy:scan`）
均通过 Wireit 连接，并以带缓存和并行执行的单个 `npm run build` 运行。

## 启动 WiFi 设置

- 默认情况下，交互式 WiFi 启动向导在 MCP 启动时**始终运行**，并在浏览器中打开 Web UI。
- 你可以使用 `ADB_WIFI_STARTUP_PROMPT=0`（或 `false` / `no` / `off`）显式禁用它。
- 当向导被禁用时（`ADB_WIFI_STARTUP_PROMPT=0`），服务器可以使用环境变量（`ADB_WIFI_PAIRING_*`、`ADB_WIFI_CONNECT_*`）而无需打开 UI。

详情见 [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md)。

## 设备选择（`serial`）

在设备上执行命令的工具支持可选的 `serial` 字段。

### 行为

- 如果你提供 `serial` → 命令针对指定设备，
- 如果你省略 `serial` 且恰好有 1 个 `device` → 服务器自动选择它，
- 如果你省略 `serial` 且有超过 1 个 `device` → 服务器返回一个清晰的错误，包含序列号列表和示例。

示例错误：

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

通过 `run-as` 在应用程序的 UID 上下文中运行命令。

### 参数

- `packageName`（必需）— 例如 `com.mparted`
- `command`（必需）— 在 `run-as` 下执行的 shell 命令
- `serial`（可选）— 目标设备

### 使用示例

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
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
- 队列槽等待时间可通过 `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` 更改（默认 `20000`）。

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

每个工具的详细文档（参数、示例）位于 `docs/tools/` 目录：

- `docs/tools/ar/` — 阿拉伯语文档
- `docs/tools/de/` — 德语文档

## CI

`.github/workflows/ci.yml` 在推送到 `main` 的 PR 时运行，同时在 `ubuntu-latest` 和 `windows-latest` 上：
- `npm ci && npm run build && npm run test:coverage`
- 单独的 `security-scan` 作业运行 Trivy CVE 扫描（HIGH/CRITICAL，`--ignore-unfixed`）
