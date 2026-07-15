# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | **[हिन्दी](README.hi.md)** | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

ADB और UIAutomator2 के माध्यम से Android डिवाइस को स्वचालित करने के लिए Android MCP Server।

यह तीन श्रेणियों में **82 MCP tools** प्रदान करता है:

| श्रेणी | Prefix | संख्या | विवरण |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | ADB के माध्यम से डिवाइस संचार (shell, install, screenshot, logcat, port forwarding, WiFi, आदि) |
| UI | `ui_*` | 32 | UIAutomator2 के माध्यम से UI स्वचालन (click, swipe, getTree, OCR, image matching, clipboard, आदि) |
| Playwright | `pw_*` | 28 | Chrome DevTools Protocol के माध्यम से WebView स्वचालन (click, eval, React tree, scroll, आदि) |

## Architecture

**100% Rust backend.** प्रत्येक tool एक struct है जो `McpTool` trait को लागू करता है (`crates/mcp-server/src/tools/mcp_tool.rs` देखें), इस परंपरा का पालन करते हुए: **एक struct = एक file**, file का नाम = tool का नाम (snake_case), उदा. `click.rs` → `ui_click`।

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # सामान्य trait
├── registry.rs           # सभी tools का केंद्रीय पंजीकरण
├── adb/                  # 22 ADB tools
├── ui/                   # 32 UI tools
└── pw/                   # 28 Playwright/WebView tools
```

Server binary (`android-mcp-server`) एक साथ MCP stdio transport (AI agents के लिए) और HTTP admin UI server (axum + Socket.io) शुरू करता है।

### Admin UI और i18n

वेब interface (admin panel) `ui/src/` में स्थित है। यह एक React 19 frontend है जिसे Rust HTTP server सर्व करता है।

```
ui/src/
├── App.tsx               # Root component — hooks और components को जोड़ता है
├── types.ts              # साझा types (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # अंतर्राष्ट्रीयकरण (12 भाषाएँ)
│   ├── index.ts          #   Bundle aggregator, t(), detectLocale()
│   ├── types.ts          #   Locale, LocaleOption types
│   └── ui/               #   UI strings (~160 keys × 12 भाषाएँ, en = source of truth)
├── hooks/                # React hooks (प्रत्येक state/logic एक अलग file में)
├── components/           # UI components (एक file = एक component)
└── utils/                # Pure helper functions (कोई React dependency नहीं)
```

### Tauri Desktop App

Admin panel एक **Tauri** desktop app में चलता है (पूर्व Electron app का विकल्प)। Tauri app एक background task में HTTP server शुरू करता है और एक WebView window खोलता है। AI clients stdio transport के लिए `android-mcp-server` binary को सीधे spawn करते हैं।

## Build

```
npm run build         # vite build (UI) + biome:check (lint) + trivy:scan (blocking gates)
npm run build:ui      # केवल admin UI bundle बनाएँ
npm run build:rust    # cargo build --release -p mcp-server (Rust backend)
npm run build:tauri   # cargo build --release -p android-ui-mcp-server-app (Tauri app)
npm run dev           # server को dev mode में चलाएँ (cargo run -p mcp-server)
npm start             # dev के समान (cargo run -p mcp-server)
```

## Tests

```
cargo test -p mcp-server    # Rust unit tests
cargo test -p mcp-common    # shared crate tests
cargo clippy -p mcp-server  # lint (pedantic/nursery gates)
```

विवरण के लिए [AGENTS.md](AGENTS.md) देखें।

## Security (Trivy CVE scan)

The project uses [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) to run [Aqua Security's Trivy](https://aquasecurity.github.io/trivy/) vulnerability scanner. `trivy-scan` downloads the official Trivy binary for your OS/CPU on first use, verifies its SHA-256 checksum, and caches it in your user cache directory. No manual installation is required.

```
npm run trivy:scan  # HIGH/CRITICAL scan (table output); configured via trivy.yaml
```

In CI (`.github/workflows/ci.yml`), the `test` job runs the full Wireit build including `trivy:scan` as a blocking gate, plus `cargo check` and `cargo clippy`. A separate `security-reports` job generates JSON + HTML reports as artifacts.

## लाइब्रेरी और टूल्स

प्रोजेक्ट एक आधुनिक टूलचेन पर बना है। प्रमुख लाइब्रेरी और टूल्स:

| टूल | संस्करण | भूमिका |
|-----|--------|-------|
| [Rust](https://www.rust-lang.org/) | stable | Backend server (82 MCP tools, HTTP, stdio, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | केवल Frontend UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | एडमिन UI बंडलर |
| [Biome](https://biomejs.dev/) | 2.x | Lint + फॉर्मेट (ESLint/Prettier का विकल्प, `all` नियम + nursery) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | कैशिंग build ऑर्केस्ट्रेटर (`npm run build` चरण जोड़ता है) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE स्कैन (`@b2bc-devkit/trivy-scan` रैपर) |
| [Tauri](https://tauri.app/) | 2.x | एडमिन डैशबर्ड के लिए डेस्कटॉप शेल (Electron का विकल्प) |

Build चरण (`vite`, `biome:check`, `trivy:scan`) Wireit के माध्यम से जुड़े हैं और कैशिंग के साथ एकल `npm run build` के रूप में चलते हैं। Rust को `cargo check` और `cargo clippy` द्वारा सत्यापित किया जाता है।

## Startup WiFi setup

- Default रूप से, interactive WiFi startup wizard MCP startup पर **हमेशा चलता है** और Web UI को browser में खोलता है।
- आप इसे `ADB_WIFI_STARTUP_PROMPT=0` (या `false` / `no` / `off`) के साथ स्पष्ट रूप से disable कर सकते हैं।
- जब wizard disabled हो (`ADB_WIFI_STARTUP_PROMPT=0`), तो server UI खोले बिना environment variables (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) का उपयोग कर सकता है।

विवरण के लिए [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) देखें।

## Device selection (`serial`)

डिवाइस पर commands execute करने वाले tools एक optional `serial` field का समर्थन करते हैं।

### Behavior

- यदि आप `serial` प्रदान करते हैं → command निर्दिष्ट डिवाइस को target करता है,
- यदि आप `serial` omit करते हैं और ठीक 1 `device` है → server इसे स्वचालित रूप से चुनता है,
- यदि आप `serial` omit करते हैं और 1 से अधिक `device` हैं → server serials की सूची और एक example के साथ स्पष्ट error लौटाता है।

Example error:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

`run-as` के माध्यम से application के UID context में command चलाता है।

### Parameters

- `packageName` (required) — उदा. `com.mparted`
- `command` (required) — `run-as` के अंतर्गत execute होने वाला shell command
- `serial` (optional) — target डिवाइस

### Usage example

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
}
```

### `run-as` requirements

- app installed होना चाहिए,
- app को `run-as` का समर्थन करना चाहिए (debuggable),
- command `sh -c` के माध्यम से execute होता है (redirections, `;`, `|`, आदि का समर्थन करता है)।

## WebView और Playwright/React tools (`pw_*`)

WebView के लिए Playwright/React tools एक active CDP connection पर काम करते हैं।

### Connection handling

- यदि कोई active connection नहीं है और ठीक **1** WebView detect होता है → connection स्वचालित रूप से स्थापित हो जाता है,
- यदि **1 से अधिक** WebView detect होते हैं → आपको `packageName` निर्दिष्ट करना होगा (सभी `pw_*` tools में काम करता है, उदा. `pw_getReactTree`, `pw_click`) या manually `ui_webview` को `connect` command के साथ उपयोग करें,
- यदि कोई WebView detect नहीं होता → सुनिश्चित करें कि WebView screen visible है और `webContentsDebuggingEnabled=true` है।

### Parallel `pw_*` invocations

- parallel calls (उदा. `pw_eval` + `pw_getReactTree`) पर RPC races से बचने के लिए `pw_*` requests प्रति controller session serialize की जाती हैं।
- Queue slot wait time को `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (default `20000`) के माध्यम से बदला जा सकता है।

### Smoke scenario (WebView + `pw_*`)

निम्नलिखित sequence आपको जल्दी से सत्यापित करने की अनुमति देता है कि CDP channel और `pw_*` tools सही ढंग से काम करते हैं।

1) उपलब्ध WebViews की सूची बनाएँ

```json
{
	"command": "list"
}
```

2) (Optional) जब कई WebViews मौजूद हों तो explicit connect

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) WebView में simple JS test

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) React tree test

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Note: `pw_getReactTree` में अब एक fast preflight है। जब current WebView में कोई React hook (`__REACT_DEVTOOLS_GLOBAL_HOOK__`) नहीं है, तो tool पूरे RPC timeout की प्रतीक्षा करने के बजाय तुरंत एक empty structure और एक `warning` लौटाता है।

Expected result:
- कोई `Not connected to any WebView` error नहीं,
- `pw_eval` के लिए सही response,
- एक returned tree (या यदि screen React app नहीं है तो एक controlled message)।

Failed `connect` पर, response अब शामिल करता है:
- `error` विशिष्ट reason के साथ (`Reason: ...`),
- `details` (`packageName`, `socketName`, एक diagnostic hint सहित)।

## Tool documentation

प्रत्येक tool का विस्तृत documentation (parameters, examples) `docs/tools/` directory में है:

- `docs/tools/ar/` — Arabic में documentation
- `docs/tools/de/` — German में documentation

## CI

`.github/workflows/ci.yml` push/PR पर `main` में चलता है, `ubuntu-latest` और `windows-latest` दोनों पर:
- `npm ci && npm run build && npm run test:coverage`
- एक अलग `security-scan` job Trivy CVE scan चलाता है (HIGH/CRITICAL, `--ignore-unfixed`)
