# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | **[हिन्दी](README.hi.md)** | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

ADB और UIAutomator2 के माध्यम से Android डिवाइस को स्वचालित करने के लिए Android MCP Server।

यह चार श्रेणियों में **83 MCP tools** प्रदान करता है:

| श्रेणी | Prefix | संख्या | विवरण |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | ADB के माध्यम से डिवाइस संचार (shell, install, screenshot, logcat, port forwarding, WiFi, आदि) |
| UI | `ui_*` | 32 | UIAutomator2 के माध्यम से UI स्वचालन (click, swipe, getTree, OCR, image matching, clipboard, आदि) |
| Playwright | `pw_*` | 28 | Chrome DevTools Protocol के माध्यम से WebView स्वचालन (click, eval, React tree, scroll, आदि) |
| Diagnostics | `diag_*` | 1 | MCP सर्वर स्व-निदान (सर्वर के आंतरिक लॉग पढ़ना — डायग्नोस्टिक्स पैनल की वही स्ट्रीम) |

## Architecture

**100% Rust backend.** प्रत्येक tool एक struct है जो `McpTool` trait को लागू करता है (`crates/mcp-server/src/tools/registry.rs` देखें), इस परंपरा का पालन करते हुए: **एक struct = एक file**, file का नाम = tool का नाम (snake_case), उदा. `click.rs` → `ui_click`।

```
crates/mcp-server/src/tools/
├── registry.rs           # सभी tools का केंद्रीय पंजीकरण
├── adb/                  # 22 ADB tools
├── ui/                   # 32 UI tools
└── pw/                   # 28 Playwright/WebView tools
```

यह एप्लिकेशन एक **native Tauri v2 desktop app** है — एक single process जो सभी backend state का स्वामी है (MCP listener, ADB, emulator cache, scrcpy, diagnostics, tool registry)। AI clients एक छोटा `android-mcp-proxy` binary spawn करते हैं जो stdio ↔ authenticated localhost TCP को Tauri host से जोड़ता है। React frontend backend के साथ exclusively Tauri के native IPC (`invoke` + `Channel<UiEvent>`) के माध्यम से संवाद करता है — कोई HTTP server नहीं, कोई Socket.IO नहीं, कोई browser WebSocket नहीं।

### Admin UI और i18n

वेब interface (admin panel) `ui/src/` में स्थित है। यह एक React 19 frontend है जिसे Tauri के WebView द्वारा लोड किया जाता है और Rust backend के साथ native IPC के माध्यम से संवाद करता है।

```
ui/src/
├── App.tsx               # Root component — hooks और components को जोड़ता है
├── nativeClient.ts       # @tauri-apps/api के लिए single import point (invoke + Channel)
├── types.ts              # साझा types (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # अंतर्राष्ट्रीयकरण (12 भाषाएँ)
│   ├── index.ts          #   Bundle aggregator, t(), detectLocale()
│   ├── types.ts          #   Locale, LocaleOption types
│   └── ui/               #   UI strings (~430 keys × 12 भाषाएँ, en = source of truth)
├── hooks/                # React hooks (प्रत्येक state/logic एक अलग file में)
│   └── useUiEvents.ts      #   Channel<UiEvent> + gap detection → resync को subscribe करता है
├── components/           # UI components (एक file = एक component)
│   └── LivePreviewSection.tsx # Native Channel<Vec<u8>> live preview (no WebSocket)
└── utils/                # Pure helper functions (कोई React dependency नहीं)
```

### Tauri Desktop App

Admin panel एक **Tauri v2** desktop app में चलता है। Tauri app ही backend है — यह MCP TCP listener शुरू करता है, सभी shared state (`AppRuntime`) का स्वामी है, और React frontend को Tauri के native WebView के माध्यम से serve करता है। AI clients `android-mcp-proxy` (एक छोटा stdio ↔ TCP bridge) spawn करते हैं जो Tauri app के MCP listener से authenticated localhost TCP के माध्यम से जुड़ता है। विवरण के लिए [ARCHITECTURE.md](ARCHITECTURE.md) देखें।


## इंस्टॉलेशन

### macOS (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # वैकल्पिक: login पर auto-start
```

Formula tray app `android-ui-mcp-server` और MCP bridge `android-mcp-proxy` को bare universal binaries के रूप में इंस्टॉल करता है — कोई `.app` bundle नहीं है। Distribution जानबूझकर casks से बचता है: Homebrew cask-installed executables पर macOS quarantine attributes propagate करता है, जिससे unsigned binaries सीधे spawn किए जाने पर hang हो जाती थीं (AI clients द्वारा launch किया गया `android-mcp-proxy` भी शामिल)। Formula-installed binaries quarantined नहीं होतीं। Retired cask से migrate कर रहे हैं? पहले `brew uninstall --cask android-ui-mcp-server` चलाएँ, फिर ऊपर बताए अनुसार formula इंस्टॉल करें।

**लोकल नेटवर्क अनुमति।** वायरलेस डिबगिंग को LAN एक्सेस चाहिए, और macOS हर कनेक्शन — ऐप द्वारा शुरू किए गए ADB सर्वर के कनेक्शन सहित — ऐप की पहचान से जोड़ता है। बाइनरी अपनी बंडल पहचान एक्ज़िक्यूटेबल में एम्बेडेड रखती है, इसलिए पहली बार नेटवर्क छूने पर macOS “आपके लोकल नेटवर्क पर डिवाइसेज़ तक पहुँचना चाहता है” प्रॉम्प्ट दिखा सकता है। एक बार स्वीकार करें; अनुमति बंडल पहचानकर्ता से जुड़ी होती है और पैकेज मैनेजर अपग्रेड में भी बनी रहती है। यदि प्रॉम्प्ट खारिज या अस्वीकार कर दिया गया था, तो पेयरिंग और कनेक्शन “No route to host” के साथ चुपचाप विफल हो जाते हैं — सिस्टम सेटिंग्स → प्राइवेसी और सिक्योरिटी → लोकल नेटवर्क में ऐप को फिर से सक्षम करें।

### Windows (Scoop)

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

Package `android-ui-mcp-server.exe` और `android-mcp-proxy.exe` को side by side इंस्टॉल करता है और tray app के लिए Start Menu shortcut बनाता है। इसके लिए WebView2 Runtime आवश्यक है, जो Windows 11 और अधिकांश up-to-date Windows 10 systems पर preinstalled होता है।
पहला MCP client connection, यदि tray app पहले से चल नहीं रही है, उसे स्वचालित रूप से शुरू कर देता है; Start Menu shortcut केवल dashboard को manually खोलने के लिए आवश्यक है।
यह पैकेज [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false) पर इंडेक्स है।

### Linux (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # वैकल्पिक: login पर auto-start
```

एक ही Homebrew formula macOS और Linux दोनों पर काम करता है। बाइनरी सिस्टम की
GTK/WebKit libraries लिंक करती हैं, इसलिए पहले अपने distribution के package
manager से इन्हें install करें — Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, Fedora:
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`। Linux पर
`brew services` एक systemd user unit register करता है।

## अपडेट और अनइंस्टॉल

App स्वयं को उसी package manager के माध्यम से up-to-date रखता है जिसने इसे इंस्टॉल किया था। Top bar इंस्टॉल किए गए version को एक छोटे chip के रूप में दिखाता है; इस पर hover करने से update details दिखती हैं। जब नया release publish होता है, तो app इसे background में download और stage करता है, और chip एक **अपडेट के लिए रीस्टार्ट करें** button में बदल जाता है।

- **macOS/Linux:** check Homebrew tap को refresh करता है और app के चलते रहने के दौरान `brew upgrade` चलाता है, इसलिए नए version में restart तुरंत होता है।
- **Windows:** Scoop किसी ऐसे application के upgrade से मना कर देता है जिसके processes चल रहे हों, इसलिए upgrade एक detached helper द्वारा apply किया जाता है जबकि app restart होता है — update के बाद पहला launch थोड़ा अधिक समय ले सकता है।

यही popover confirmation के साथ **अनइंस्टॉल करें** भी offer करता है। App बंद हो जाता है और एक detached helper इसे पूरी तरह हटा देता है: macOS/Linux पर यह पहले Homebrew service रोकता है ताकि service manager (launchd/systemd) बंद हो रहे app को relaunch न कर सके, फिर formula uninstall करता है; Windows पर यह app के बंद होने का इंतज़ार करता है, बचे हुए `android-mcp-proxy` processes terminate करता है और `scoop uninstall` चलाता है। दोनों paths application data directory भी हटाते हैं। अन्य applications (MCP clients) द्वारा `android-mcp-proxy` के लिए बनाई गई configuration entries अछूती रहती हैं, क्योंकि वे उन्हीं applications की हैं।

## स्थायी UiAutomator2 सर्वर

हर कनेक्ट किए गए डिवाइस के लिए बैकएंड इंस्ट्रूमेंटेशन के तहत एक स्थायी [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server) (v10.6.6) चालू रखता है। `ui_*` टूल (UI ट्री, tap/swipe क्रियाएँ, स्क्रीनशॉट) सर्वर के चलते उससे सेवा होते हैं और अन्यथा सामान्य `adb shell` कमांड पर पारदर्शी रूप से वापस जाते हैं।

- दोनों सर्वर APK GitHub Releases से `~/.android-mcp-server/` में एक बार डाउनलोड होते हैं, पिन किए गए SHA-256 डाइजेस्ट (scrcpy सर्वर JAR की तरह) से सत्यापित होते हैं, और केवल अनुपस्थित या पुराने होने पर इंस्टॉल होते हैं।
- प्रत्येक डिवाइस की स्थिति (`stopped / installing / starting / running / error / disabled`), सर्वर संस्करण और लोकल फ़ॉरवर्ड पोर्ट एडमिन UI में दिखाया जाता है — **कनेक्टेड डिवाइस** हेडर विजेट (ADB और scrcpy विजेट के साथ) तथा प्रत्येक सत्र के विवरण में।
- इस सुविधा को रनटाइम पर टॉगल किया जा सकता है (विजेट पॉपओवर में ग्लोबल स्विच / प्रति-डिवाइस पुनः आरंभ) या स्टार्टअप पर `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1` से अक्षम किया जा सकता है।

## लाइव पूर्वावलोकन (scrcpy)

एडमिन UI किसी डिवाइस की स्क्रीन को scrcpy v3.1 प्रोटोकॉल से मिरर कर सकती है: सर्वर JAR प्रत्येक सत्र में पुश होता है और ADB रिवर्स टनल के माध्यम से H.264 (अधिकतम 768 px / 30 fps / 4 Mbps) स्ट्रीम करता है, जिसे फ़्रंटएंड में WebCodecs (`@yume-chan/scrcpy-decoder-webcodecs`) से डिकोड किया जाता है। टच इनपुट scrcpy कंट्रोल सॉकेट से वापस इंजेक्ट होता है। प्रत्येक डिवाइस की स्ट्रीमिंग स्थिति **कनेक्टेड डिवाइस** हेडर के scrcpy विजेट में दिखाई जाती है।

## Build

सभी build और quality gates [Wireit](https://github.com/google/wireit) (Google का incremental build orchestrator) के माध्यम से जुड़े हैं, content-hash caching के साथ — `npm run build` को पुनः चलाने पर वे चरण स्किप हो जाते हैं जिनके inputs नहीं बदले हैं।

```
npm run verify             # FULL verification (Wireit-cached):
                            #   quality gates (build) + release builds (rust, tauri)
npm run build              # quality gates only:
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # केवल admin UI bundle बनाएँ (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (Rust backend)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (Tauri app)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### Rust गुणवत्ता, प्रोफाइलिंग और विश्लेषण गेट्स

```
npm run setup:rust-tools   # cross-platform bootstrap — नीचे दिए गए सभी tools इंस्टॉल करता है
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, dylint/miri के लिए nightly toolchains)

# Blocking gates (`npm run build` द्वारा Wireit के माध्यम से चलाए जाते हैं):
npm run cargo:fmt          # cargo fmt --check (formatting)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (advisories, bans, licenses, sources)
npm run cargo:machete      # cargo machete (unused dependencies)

# Nightly-only gates (अलग rust-analysis.yml CI workflow):
npm run cargo:dylint       # company custom lints (nightly-2026-10-15)
npm run cargo:miri         # memory-safety / UB detection (nightly)
npm run cargo:nightly      # दोनों: cargo:dylint + cargo:miri (Wireit-cached)

# Benchmarks (on demand):
npm run bench              # criterion CPU benchmarks
npm run bench:callgrind    # gungraun (Callgrind) instruction-count benchmarks

# Profiling (on demand):
npm run profile:flamegraph # CPU flamegraph
npm run profile:samply     # CPU sampling profiler
npm run profile:dhat       # heap profiling (feature dhat-heap)
```

## Tests

```
cargo test -p mcp-server    # Rust unit tests
npm run test:e2e            # build:rust (Wireit) + Playwright e2e tests
cargo run -p mcp-server --example uia2_live
                            # कनेक्ट किए गए डिवाइस/एमुलेटर पर
                            # UiAutomator2 लाइव एंड-टू-एंड सत्यापन (पहला तर्क serial)
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # वास्तविक डिवाइस पर Wireless debugging पेयरिंग का लाइव सत्यापन;
                            # फोन पर छह अंकों वाला पेयरिंग संवाद खुला होना चाहिए
```

विवरण के लिए [AGENTS.md](AGENTS.md) देखें।

## Security (Trivy CVE scan)

प्रोजेक्ट [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) का उपयोग करता है ताकि [Aqua Security के Trivy](https://aquasecurity.github.io/trivy/) vulnerability scanner को चलाया जा सके। `trivy-scan` पहले उपयोग पर आपके OS/CPU के लिए official Trivy binary डाउनलोड करता है, इसके SHA-256 checksum को सत्यापित करता है, और इसे आपके user cache directory में cache करता है। किसी manual installation की आवश्यकता नहीं है।

```
npm run trivy:scan  # HIGH/CRITICAL scan (table output); trivy.yaml द्वारा configured
```

CI (`.github/workflows/ci.yml`) में, `test` job पूरा Wireit build चलाता है जिसमें `trivy:scan` एक blocking gate के रूप में शामिल है, साथ ही `cargo fmt --check`, `cargo Clippy`, `cargo deny check`, `cargo machete`, और `cargo test`। एक अलग `security-reports` job JSON + HTML reports को artifacts के रूप में generate करता है।

## लाइब्रेरी और टूलिंग

प्रोजेक्ट एक आधुनिक, CPU-conscious toolchain पर बना है। प्रमुख लाइब्रेरी और tools:

| टूल | संस्करण | भूमिका |
|------|---------|------|
| [Rust](https://www.rust-lang.org/) | stable | Backend (83 MCP tools, Tauri host, proxy, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | केवल Frontend UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | एडमिन UI बंडलर |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | कैशिंग build ऑर्केस्ट्रेटर (सभी `npm run build` / `verify` चरण जोड़ता है) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE स्कैन (`@b2bc-devkit/trivy-scan` रैपर) |
| [Tauri](https://tauri.app/) | 2.x | एडमिन डैशबर्ड के लिए डेस्कटॉप शेल (Electron का विकल्प) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | Dependency / license / security audit (Wireit gate) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | Unused dependency detection (Wireit gate) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | Custom company lints (`tools/dylint/company_lints`, nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | `unsafe` code के लिए memory-safety / UB detection (nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | CPU benchmarks + regression detection |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | Instruction-count benchmarks (deterministic, no noise) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | CPU profiling (flamegraph visualization) |
| [samply](https://github.com/mstange/samply) | 0.13.x | CPU sampling profiler |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | Heap profiling + allocation site analysis |


## Startup WiFi setup

- Interactive WiFi setup wizard admin dashboard UI में उपलब्ध है (Tauri app या Tauri app)।
- Pairing और connection wizard UI के माध्यम से किए जाते हैं — कोई environment variables की आवश्यकता नहीं।

विवरण के लिए [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) देखें।

## Device selection (`serial`)

डिवाइस पर commands execute करने वाले tools एक optional `serial` field का समर्थन करते हैं।

### Behavior

- यदि आप `serial` प्रदान करते हैं → command निर्दिष्ट डिवाइस को target करता है,
- यदि आप `serial` omit करते हैं और ठीक 1 `device` है → server इसे स्वचालित रूप से चुनता है,
- यदि आप `serial` omit करते हैं और 1 से अधिक `device` हैं → server serials की सूची और एक example के साथ स्पष्ट error लौटाता है।

Example error:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

`run-as` के माध्यम से application के UID context में command चलाता है।

### Parameters

- `packageName` (required) — उदा. `com.example.myapp`
- `command` (required) — `run-as` के अंतर्गत execute होने वाला shell command
- `serial` (optional) — target डिवाइस

### Usage example

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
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

प्रत्येक tool का विस्तृत documentation (parameters, examples) compile time पर सीधे binary में embedded है (`include_dir!` / `include_str!` in `src-tauri/src/embedded.rs`)। Source files `docs/tools/` में हैं और 12 भाषाओं में उपलब्ध हैं:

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

जब localized doc उपलब्ध नहीं है, tool स्वचालित रूप से English पर वापस जाता है।
- `docs/tools/de/` — German में documentation

## CI

`.github/workflows/ci.yml` push/PR पर `main` में चलता है (paths-filtered) और इसे manually भी trigger किया जा सकता है:
- **`test` job** — `ubuntu-latest`: `npm ci`, `npm run build` (Wireit quality gates), `cargo fmt --check`, `cargo clippy`, `cargo deny check`, `cargo machete` और एक instrumented `cargo nextest` run जो test gate और 100% line-coverage gate दोनों को serve करता है; version tags पर `macos-latest` matrix में join करता है
- **`test-windows` job** — `windows-2025-vs2026`: same gates, skipped जब diff Windows को affect नहीं कर सकता (कोई `src-tauri/`, Cargo या workflow changes नहीं)
- **`security-reports` job** — `ubuntu-latest`: blocking Trivy CVE gate और artifacts के रूप में JSON + HTML reports

किसी भी heavy job की failure पूरे run को cancel कर देती है, ताकि sibling jobs minutes burn करने के बजाय तुरंत बंद हो जाएँ।
