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

प्रत्येक tool एक class के रूप में लागू किया गया है जो `McpTool` interface को लागू करता है (`src/tools/McpTool.ts` देखें), Java-जैसी परंपरा का पालन करते हुए: **एक class = एक file**, file का नाम = class का नाम (PascalCase), उदा. `DevicesTool.ts` → `adb_devices`।

```
src/tools/
├── McpTool.ts            # सामान्य interface
├── registry.ts           # सभी tools का केंद्रीय पंजीकरण
├── invocationContext.ts  # logging के लिए AsyncLocalStorage context
├── toolProgress.ts       # Progress reporting
├── adb/                  # 22 ADB tools
├── ui/                   # 32 UI tools
└── pw/                   # 28 Playwright/WebView tools
```

### Admin UI और i18n

वेब interface (admin panel) `ui/src/` में स्थित है। इसे एक मॉड्यूलर React 19
architecture पर फिर से बनाया गया है — प्रत्येक component, hook, और util एक अलग
file है जिसमें JSDoc है।

```
ui/src/
├── App.tsx               # Root component — hooks और components को जोड़ता है (~600 lines)
├── types.ts              # साझा types (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # अंतर्राष्ट्रीयकरण (12 भाषाएँ)
│   ├── index.ts          #   Bundle aggregator, t(), detectLocale()
│   ├── types.ts          #   Locale, LocaleOption types
│   └── ui/               #   UI strings (~160 keys × 12 भाषाएँ, en = source of truth)
├── hooks/                # React hooks (प्रत्येक state/logic एक अलग file में)
│   ├── useSocket.ts      #   Socket.io connection + diagnostic-snapshot/log events
│   ├── useBootstrap.ts   #   Initial /bootstrap fetch (TanStack Query)
│   ├── useWizard.ts      #   Wizard state + API handlers (transport, pairing, connect)
│   ├── useSessions.ts    #   Session प्रबंधन (disconnect, reconnect, quick-reconnect)
│   ├── useConsole.ts     #   Console auto-scroll + SimpleBar ref
│   ├── useConnectLookup.ts # Connect-lookup info alert fade animation
│   └── useTools.ts       #   Tool expansion + MD docs fetch
├── components/           # UI components (एक file = एक component)
│   ├── Header.tsx        #   Header (logo, ADB, language, theme, pin)
│   ├── InfoSection.tsx   #   Status/info banner
│   ├── SessionsList.tsx  #   Active sessions + quick reconnect
│   ├── Wizard.tsx        #   4-step pairing wizard (USB/WiFi/QR/Manual/Connect)
│   ├── AgentsList.tsx    #   AI agents with badges
│   ├── ToolProgress.tsx  #   Progress bars के साथ call history
│   ├── ToolsList.tsx     #   MD docs और history के साथ tool सूची
│   └── Diagnostics.tsx   #   Diagnostics panel (console, phase, socket, logs)
└── utils/                # Pure helper functions (कोई React dependency नहीं)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

English bundle (`i18n/ui/en.ts`) UI keys के लिए source of truth है — अन्य
भाषाएँ runtime पर `en` से missing keys inherit करती हैं। Keys type-safe हैं
(`UiStrings = typeof en`), इसलिए key में कोई typo compile time पर `tsc` द्वारा पकड़ा जाता है।

### Electron

Admin panel एक समर्पित **Electron** app (v43) में चलता है, सिस्टम के
default browser के बजाय। MCP server main process है — startup और
HTTP port चुनने के बाद, यह Electron process को एक detached
child (`stdio: 'ignore'`) के रूप में spawn करता है, जो temp file से port पढ़ता है और
`http://127.0.0.1:{port}/` को load करता है। यह server के stdio को AI
agent (MCP protocol) से जुड़ा रखता है, जबकि Electron स्वतंत्र रूप से UI window के रूप में चलता है।

जब Electron उपलब्ध नहीं है (उदा. CI, headless environments), तो server
स्वचालित रूप से fallback के रूप में default browser खोलता है।

```
electron/
└── launcher.cjs        # Electron मुख्य प्रक्रिया — एकमात्र entry point, सर्वर शुरू करता है + dashboard खोलता है
```

## Build

```
npm run build         # vite build (UI) + tsc (server) + knip + trivy:scan (blocking gates)
npm run build:ui      # केवल admin UI bundle बनाएँ
npm run build:full    # build (same as build, kept for backward compatibility)
npm run knip          # standalone dead-code scan (knip)
npm run dev           # server को dev mode में चलाएँ (tsx, auto-spawn Electron)
npm start             # compiled server चलाएँ (node dist/index.js, auto-spawn Electron)
npm run electron      # Electron standalone चलाएँ (पहले से चल रहे server से जुड़ता है)
```

## Tests

```
npm test             # पूरा suite (vitest run); MCP_TEST_SERIAL के बिना e2e skip हो जाता है
npm run test:watch   # watch mode
npm run test:coverage
npm run test:emulator  # एक AVD emulator boot करें और पूरे tests चलाएँ (e2e + test agent)
npm run test:device    # एक real device चुनें और पूरे tests चलाएँ
```

विवरण के लिए [AGENTS.md](AGENTS.md) देखें।

## Security (Trivy CVE scan)

The project uses [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) to run [Aqua Security's Trivy](https://aquasecurity.github.io/trivy/) vulnerability scanner. `trivy-scan` downloads the official Trivy binary for your OS/CPU on first use, verifies its SHA-256 checksum, and caches it in your user cache directory. No manual installation is required.

There is one `npm run trivy:scan` task, configured via `trivy.yaml`.

```
npm run trivy:scan  # HIGH/CRITICAL scan (table output); configured via trivy.yaml
```

In CI (`.github/workflows/ci.yml`), the `test` job runs the full Wireit build including `trivy:scan` as a blocking gate, and a separate `security-reports` job generates JSON + HTML reports as artifacts.

## Dead code analysis (Knip)

यह project [Knip](https://knip.dev/) का उपयोग unused files, exports, dependencies, और types का पता लगाने के लिए करता है।
Knip `npm run build` में एक **blocking step** है (`tsc` के बाद), इसलिए कोई भी dead code build को
local और CI दोनों में fail कर देगा।

```
npm run knip              # standalone scan (issues मिलने पर exit code 1)
npx knip --no-exit-code   # exit code के बिना report
```

Configuration `knip.json` में है। Entry points: `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(knip `src/index.ts` और `ui/src/main.tsx` को `package.json`/`tsconfig.json` से auto-detect करता है)।

## लाइब्रेरी और टूल्स

प्रोजेक्ट एक आधुनिक, CPU-संवेदनशील टूलचेन पर बना है। प्रमुख लाइब्रेरी और टूल्स:

| टूल | संस्करण | भूमिका |
|-----|--------|-------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | टाइप-सेफ सर्वर + UI (strict मोड) |
| [Vite](https://vitejs.dev/) | 8.x | एडमिन UI बंडलर (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | टेस्ट रनर (यूनिट + कॉन्ट्रैक्ट + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + फॉर्मेट (ESLint/Prettier का विकल्प, `all` नियम + nursery) |
| [Knip](https://knip.dev/) | 6.x | डेड-कोड विश्लेषण (ब्लॉकिंग build चरण) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | कैशिंग build ऑर्केस्ट्रेटर (`npm run build` चरण जोड़ता है) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE स्कैन (`@b2bc-devkit/trivy-scan` रैपर) |
| [Electron](https://www.electronjs.org/) | 43.x | एडमिन डैशबोर्ड के लिए डेस्कटॉप शेल |

सभी build चरण (`tsc`, `vite`, `knip`, `biome:check`, `trivy:scan`)
Wireit के माध्यम से जुड़े हैं और कैशिंग व समानांतर निष्पादन के साथ एकल `npm run build` के रूप में चलते हैं।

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
