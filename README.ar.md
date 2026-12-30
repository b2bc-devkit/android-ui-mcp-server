# android-ui-mcp-server

<!-- LANG_NAV_START -->
**[العربية](README.ar.md)** | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

خادم Android MCP لأتمتة أجهزة Android عبر ADB و UIAutomator2.

يوفّر **83 أداة MCP** في أربع فئات:

| الفئة | البادئة | العدد | الوصف |
|--------|--------|-------|-------------|
| ADB | `adb_*` | 22 | الاتصال بالأجهزة عبر ADB (shell، التثبيت، لقطة الشاشة، logcat، إعادة توجيه المنافذ، WiFi، إلخ) |
| UI | `ui_*` | 32 | أتمتة واجهة المستخدم عبر UIAutomator2 (النقر، السحب، getTree، OCR، مطابقة الصور، الحافظة، إلخ) |
| Playwright | `pw_*` | 28 | أتمتة WebView عبر Chrome DevTools Protocol (النقر، eval، شجرة React، التمرير، إلخ) |
| Diagnostics | `diag_*` | 1 | التشخيص الذاتي لخادم MCP (قراءة السجلات الداخلية للخادم — نفس التدفق المعروض في لوحة التشخيص) |

## البنية

**خلفية Rust بنسبة 100%.** كل أداة مُنفَّذة كبنية (struct) تُطبِّق سمة `McpTool` trait (انظر `crates/mcp-server/src/tools/registry.rs`)، باتباع الاصطلاح: **بنية واحدة = ملف واحد**، اسم الملف = اسم الأداة (snake_case)، مثال: `click.rs` ← `ui_click`.

```
crates/mcp-server/src/tools/
├── registry.rs           # التسجيل المركزي لجميع الأدوات
├── adb/                  # 22 أداة ADB
├── ui/                   # 32 أداة UI
└── pw/                   # 28 أداة Playwright/WebView
```

التطبيق عبارة عن **تطبيق سطح مكتب أصلي بـ Tauri v2** — عملية واحدة تمتلك كل حالة الخلفية (مستمع MCP، ADB، ذاكرة التخزين المؤقت للمحاكي، scrcpy، التشخيصات، سجل الأدوات). يقوم عملاء الذكاء الاصطناعي بتشغيل ثنائي `android-mcp-proxy` صغير الذي يربط stdio ↔ TCP محلي مصدّق إلى مضيف Tauri. يتواصل واجهة React الأمامية مع الخلفية حصريًا عبر IPC الأصلي لـ Tauri (`invoke` + `Channel<UiEvent>`) — لا يوجد خادم HTTP، لا Socket.IO، لا WebSocket للمتصفح.

### واجهة الإدارة و i18n

توجد واجهة الويب (لوحة الإدارة) في `ui/src/`. وهي واجهة أمامية بـ React 19 يتم تحميلها بواسطة WebView الخاص بـ Tauri وتتواصل مع الخلفية Rust عبر IPC الأصلي.

```
ui/src/
├── App.tsx               # المكوّن الجذري — يربط الخطّافات والمكوّنات
├── nativeClient.ts       # Single import point for @tauri-apps/api (invoke + Channel)
├── types.ts              # الأنواع المشتركة (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # التدويل (12 لغة)
│   ├── index.ts          #   مجمّع الحزم، t()، detectLocale()
│   ├── types.ts          #   أنواع Locale, LocaleOption
│   └── ui/               #   سلاسل واجهة المستخدم (~430 مفتاح × 12 لغة، en = المصدر المرجعي)
├── hooks/                # خطّافات React (كل حالة/منطق في ملف منفصل)
│   └── useUiEvents.ts      #   Subscribes to Channel<UiEvent> + gap detection → resync
├── components/           # مكوّنات واجهة المستخدم (ملف واحد = مكوّن واحد)
│   └── LivePreviewSection.tsx # Native Channel<Vec<u8>> live preview (no WebSocket)
└── utils/                # دوال مساعدة نقية (بدون اعتماد على React)
```

### تطبيق Tauri لسطح المكتب

تعمل لوحة الإدارة في تطبيق **Tauri v2** لسطح المكتب. تطبيق Tauri هو الخلفية — يبدأ مستمع MCP TCP، ويمتلك كل الحالة المشتركة (`AppRuntime`)، ويقدم واجهة React الأمامية عبر WebView الأصلي لـ Tauri. يقوم عملاء الذكاء الاصطناعي بتشغيل `android-mcp-proxy` (جسر صغير بين stdio ↔ TCP) الذي يتصل بمستمع MCP الخاص بتطبيق Tauri عبر TCP محلي مصدّق. راجع [ARCHITECTURE.md](ARCHITECTURE.md) للتفاصيل.

## التثبيت

### macOS (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # اختياري: التشغيل التلقائي عند تسجيل الدخول
```

تُثبِّت الصيغة تطبيق الـ tray `android-ui-mcp-server` وجسر MCP `android-mcp-proxy` كثنائيات عالمية مجردة — لا توجد حزمة `.app`. يتعمّد التوزيع تجنّب الـ casks: فـ Homebrew يمرِّر سمات الحجر الصحي في macOS إلى الملفات التنفيذية المثبَّتة عبر cask، مما كان يجعل الثنائيات غير الموقّعة تتعطّل عند تشغيلها مباشرة (بما في ذلك `android-mcp-proxy` الذي يُشغّله عملاء الذكاء الاصطناعي). الثنائيات المثبَّتة عبر الصيغة لا تخضع للحجر الصحي. هل تنتقل من الـ cask المُلغى؟ شغِّل `brew uninstall --cask android-ui-mcp-server` أولاً، ثم ثبِّت الصيغة كما هو موضح أعلاه.

**إذن الشبكة المحلية.** يتطلب تصحيح الأخطاء اللاسلكي الوصول إلى LAN، وينسب macOS كل اتصال — بما فيها اتصالات خادم ADB الذي يشغّله التطبيق — إلى هوية التطبيق. يحمل الملف الثنائي هوية الحزمة مضمّنة في الملف التنفيذي، لذا عند أول اتصال بالشبكة يمكن أن يعرض macOS مطالبة «يريد الوصول إلى الأجهزة على شبكتك المحلية». وافق عليها مرة واحدة؛ الإذن مرتبط بمعرّف الحزمة ويبقى عبر ترقيات مدير الحزم. إذا تم رفض المطالبة أو تجاهلها، يفشل الاقتران والاتصال بصمت مع «No route to host» — أعد تفعيل التطبيق في إعدادات النظام → الخصوصية والأمن → الشبكة المحلية.

### Windows (Scoop)

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

تُثبِّت الحزمة `android-ui-mcp-server.exe` و`android-mcp-proxy.exe` جنبًا إلى جنب، وتُنشئ اختصارًا في قائمة Start لتطبيق الـ tray. تتطلّب الحزمة WebView2 Runtime المثبَّت مسبقًا على Windows 11 ومعظم أنظمة Windows 10 المحدَّثة.
أول اتصال من عميل MCP يشغّل تطبيق صينية النظام تلقائيًا إذا لم يكن قيد التشغيل بالفعل؛ ولا حاجة إلى اختصار قائمة ابدأ إلا لفتح لوحة التحكم يدويًا.
الحزمة مفهرسة على [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false).

### Linux (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # اختياري: التشغيل التلقائي عند تسجيل الدخول
```

نفس صيغة Homebrew تخدم macOS وLinux. ترتبط الثنائيات بمكتبات GTK/WebKit
الخاصة بالنظام، لذا ثبّتها أولاً باستخدام مدير حزم التوزيعة — Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`، Fedora:
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`. على Linux
يُسجّل `brew services` وحدة مستخدم systemd.

## التحديثات وإلغاء التثبيت

يُبقي التطبيق نفسه محدَّثًا عبر مدير الحزم الذي ثبَّته. يعرض الشريط العلوي الإصدار المثبَّت كشريحة صغيرة، ويُظهر التمرير فوقها تفاصيل التحديث. عند نشر إصدار جديد، يُنزّله التطبيق ويُجهّزه في الخلفية، وتتحوّل الشريحة إلى زر **إعادة التشغيل للتحديث**.

- **macOS/Linux:** يُحدّث الفحص مستودع tap الخاص بـ Homebrew ويُشغّل `brew upgrade` بينما يستمر التطبيق في العمل، لذا تكون إعادة التشغيل إلى الإصدار الجديد فورية.
- **Windows:** يرفض Scoop ترقية تطبيق لا تزال عملياته نشطة، لذا تُطبَّق الترقية بواسطة مساعد منفصل أثناء إعادة تشغيل التطبيق — وقد يستغرق التشغيل الأول بعد التحديث وقتًا أطول قليلاً.

كما يوفّر العنصر المنبثق نفسه خيار **إلغاء التثبيت** بعد تأكيد. يُغلَق التطبيق، ويزيله مساعد منفصل بالكامل: على macOS/Linux يوقف خدمة Homebrew أولاً حتى لا يعيد مدير الخدمات (launchd/systemd) تشغيل التطبيق أثناء خروجه، ثم يُلغي تثبيت الصيغة؛ وعلى Windows ينتظر خروج التطبيق، ويُنهي عمليات `android-mcp-proxy` المتبقية ويُشغّل `scoop uninstall`. يزيل كلا المسارين أيضًا دليل بيانات التطبيق. أما إدخالات التكوين التي أنشأتها التطبيقات الأخرى (عملاء MCP) لـ `android-mcp-proxy` فتُترك دون مساس، لأنها ملك لتلك التطبيقات.

## خادم UiAutomator2 الدائم

يحتفظ الـ backend بخادم [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server) (v10.6.6) دائمًا يعمل تحت instrumentation لكل جهاز متصل. تُخدَّم أدوات `ui_*` (شجرة UI، إجراءات tap/swipe، لقطات الشاشة) عبره ما دام يعمل، وتعود بشكل شفاف إلى أوامر `adb shell` العادية عند غيابه.

- يتم تنزيل ملفَي APK للخادم مرة واحدة من GitHub Releases إلى `~/.android-mcp-server/` والتحقق منهما مقابل بصمات SHA-256 مثبتة (مثل ملف JAR لخادم scrcpy)، ولا يُثبَّتان إلا عند غيابهما أو قِدَمهما.
- تظهر حالة كل جهاز (`stopped / installing / starting / running / error / disabled`) وإصدار الخادم ومنفذ إعادة التوجيه المحلي في واجهة الإدارة — في عناصر ترويسة **الأجهزة المتصلة** (بجوار عنصرَي ADB وscrcpy) وفي تفاصيل كل جلسة.
- يمكن تبديل الميزة أثناء التشغيل (مفتاح عام / إعادة تشغيل لكل جهاز في نافذة العنصر المنبثقة) أو تعطيلها عند بدء التشغيل عبر `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1`.

## المعاينة الحية (scrcpy)

يمكن لواجهة الإدارة عكس شاشة الجهاز باستخدام بروتوكول scrcpy v3.1: يُدفَع ملف JAR للخادم في كل جلسة ويبث H.264 (حتى 768 px / 30 fps / 4 ميغابت/ث) عبر نفق ADB reverse، ويُفَكّ ترميزه في الواجهة الأمامية باستخدام WebCodecs (`@yume-chan/scrcpy-decoder-webcodecs`). تُحقَن إدخالات اللمس عائدةً عبر مقبس التحكم في scrcpy. تظهر حالة البث لكل جهاز في عنصر scrcpy ضمن ترويسة **الأجهزة المتصلة**.

## البناء

جميع بوابات البناء والجودة متصلة عبر [Wireit](https://github.com/google/wireit) (منسّق البناء التزايدي من Google) مع تخزين مؤقت قائم على تجزئة المحتوى — إعادة تشغيل `npm run build` تتخطى أي خطوة لم تتغير مدخلاتها.

```
npm run verify             # تحقق كامل (Wireit-cached):
                            #   بوابات الجودة (build) + بناءات الإصدار (rust, tauri)
npm run build              # بوابات الجودة فقط:
                            #   vite build (واجهة المستخدم) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # بناء حزمة واجهة الإدارة فقط (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (خلفية Rust)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (تطبيق Tauri)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### بوابات الجودة والتنميط والتحليل لـ Rust

```
npm run setup:rust-tools   # تمهيد متعدد المنصات — يثبّت جميع الأدوات أدناه
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, سلاسل أدوات nightly لـ dylint/miri)

# بوابات مُحجِبة (يُشغّلها `npm run build` عبر Wireit):
npm run cargo:fmt          # cargo fmt --check (التنسيق)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (advisories, bans, licenses, sources)
npm run cargo:machete      # cargo machete (التبعيات غير المستخدمة)

# بوابات nightly فقط (سير عمل CI منفصل rust-analysis.yml):
npm run cargo:dylint       # lints مخصصة للشركة (nightly-2026-10-15)
npm run cargo:miri         # كشف سلامة الذاكرة / UB (nightly)
npm run cargo:nightly      # كلاهما: cargo:dylint + cargo:miri (Wireit-cached)

# المعايير (عند الطلب):
npm run bench              # معايير CPU عبر criterion
npm run bench:callgrind    # معايير عدّ التعليمات عبر gungraun (Callgrind)

# التنميط (عند الطلب):
npm run profile:flamegraph # مخطط اللهب CPU
npm run profile:samply     # مُنمِّط أخذ عينات CPU
npm run profile:dhat       # تنميط الكومة (feature dhat-heap)
```

## الاختبارات

```
cargo test -p mcp-server    # اختبارات وحدة Rust
npm run test:e2e            # build:rust (Wireit) + اختبارات e2e عبر Playwright
cargo run -p mcp-server --example uia2_live
                            # التحقق المباشر من UiAutomator2 من الطرف إلى الطرف على
                            # جهاز/محاكي متصل (serial كأول وسيط)
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # التحقق المباشر من إقران Wireless debugging على جهاز حقيقي؛
                            # يجب أن يكون مربع حوار الإقران ذو الرمز المكوّن من ستة أرقام مفتوحاً
```

انظر [AGENTS.md](AGENTS.md) للاطلاع على التفاصيل.

## الأمان (فحص Trivy CVE)

يستخدم المشروع [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) لتشغيل
ماسح الثغرات [Trivy](https://aquasecurity.github.io/trivy/) الخاص بـ Aqua Security.
يقوم `trivy-scan` بتنزيل الثنائي الرسمي لـ Trivy المناسب لنظام التشغيل/المعالج عند الاستخدام الأول، والتحقق من
checksum SHA-256 الخاص به، وتخزينه مؤقتًا في دليل ذاكرة التخزين المؤقت للمستخدم. لا يلزم التثبيت اليدوي.

```
npm run trivy:scan  # فحص HIGH/CRITICAL (إخراج جدولي)؛ مُكوّن عبر trivy.yaml
```

في CI (`.github/workflows/ci.yml`)، تُشغّل مهمة `test` البناء الكامل لـ Wireit بما في ذلك `trivy:scan` كـ
بوابة مُحجِبة، بالإضافة إلى `cargo fmt --check` و `cargo clippy` و `cargo deny check` و `cargo machete` و `cargo test`.
وتُنشئ مهمة `security-reports` منفصلة تقارير JSON + HTML كمخرجات (artefacts).

## المكتبات والأدوات

يبنى المشروع على سلسلة أدوات حديثة ومراعية للمعالج. المكتبات والأدوات الرئيسية:

| الأداة | الإصدار | الدور |
|-------|---------|------|
| [Rust](https://www.rust-lang.org/) | stable | الخلفية (83 أداة MCP، مضيف Tauri، proxy، scrcpy، OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | واجهة المستخدم الأمامية فقط (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | حازم واجهة الإدارة |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | منسّق بناء مع تخزين مؤقت (يربط جميع خطوات `npm run build` / `verify`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | فحص CVE عالي/حرج (غلاف `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | سطح مكتب للوحة التحكم (يحل محل Electron) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | تدقيق التبعيات / الترخيص / الأمان (بوابة Wireit) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | كشف التبعيات غير المستخدمة (بوابة Wireit) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | lints مخصصة للشركة (`tools/dylint/company_lints`، nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | كشف سلامة الذاكرة / UB للكود `unsafe` (nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | معايير CPU + كشف الانحدار |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | معايير عدّ التعليمات (حتمية، بدون ضجيج) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | تنميط CPU (تصور مخطط اللهب) |
| [samply](https://github.com/mstange/samply) | 0.13.x | مُنمِّط أخذ عينات CPU |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | تنميط الكومة + تحليل مواقع التخصيص |


## إعداد WiFi عند بدء التشغيل

- معالج إعداد WiFi التفاعلي متاح في لوحة الإدارة (Tauri app).
- يتم الاقتران والاتصال عبر معالج واجهة المستخدم — لا حاجة لمتغيرات البيئة.

انظر [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) للاطلاع على التفاصيل.

## اختيار الجهاز (`serial`)

تدعم الأدوات التي تُنفّذ أوامر على جهاز حقل `serial` اختياري.

### السلوك

- إذا قدّمت `serial` ← يستهدف الأمر الجهاز المحدد،
- إذا حذفت `serial` وكان هناك جهاز `device` واحد بالضبط ← يختاره الخادم تلقائيًا،
- إذا حذفت `serial` وكان هناك أكثر من جهاز `device` واحد ← يُرجع الخادم خطأً واضحًا مع قائمة بالأرقام التسلسلية ومثال.

مثال على الخطأ:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

يُشغّل أمرًا في سياق UID الخاص بالتطبيق عبر `run-as`.

### المُعاملات

- `packageName` (مطلوب) — مثلًا `com.example.myapp`
- `command` (مطلوب) — أمر shell يُنفَّذ تحت `run-as`
- `serial` (اختياري) — الجهاز المستهدف

### مثال على الاستخدام

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
}
```

### متطلبات `run-as`

- يجب أن يكون التطبيق مُثبَّتًا،
- يجب أن يدعم التطبيق `run-as` (قابل للتصحيح)،
- يُنفَّذ الأمر عبر `sh -c` (يدعم إعادة التوجيه، `;`، `|`، إلخ).

## أدوات WebView و Playwright/React (`pw_*`)

تعمل أدوات Playwright/React الخاصة بـ WebView على اتصال CDP نشط.

### التعامل مع الاتصال

- إذا لم يكن هناك اتصال نشط وتم اكتشاف **1** WebView بالضبط ← يُنشأ الاتصال تلقائيًا،
- إذا تم اكتشاف **أكثر من** WebView واحد ← يجب تحديد `packageName` (يعمل في جميع أدوات `pw_*`، مثل `pw_getReactTree`، `pw_click`) أو استخدام `ui_webview` يدويًا مع الأمر `connect`،
- إذا لم يتم اكتشاف أي WebView ← تأكد من أن شاشة WebView مرئية وأن `webContentsDebuggingEnabled=true`.

### الاستدعاءات المتوازية لـ `pw_*`

- تُسلسَل طلبات `pw_*` لكل جلسة تحكّم لتجنّب سباقات RPC عند الاستدعاءات المتوازية (مثل `pw_eval` + `pw_getReactTree`).

### سيناريو الفحص السريع (WebView + `pw_*`)

التسلسل التالي يتيح لك التحقق بسرعة من أن قناة CDP وأدوات `pw_*` تعمل بشكل صحيح.

1) عرض قائمة WebViews المتاحة

```json
{
	"command": "list"
}
```

2) (اختياري) اتصال صريح عند وجود عدة WebViews

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) اختبار JS بسيط في WebView

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) اختبار شجرة React

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

ملاحظة: أصبح لدى `pw_getReactTree` الآن فحص مسبق سريع. عندما لا يحتوي WebView الحالي على خطّاف React (`__REACT_DEVTOOLS_GLOBAL_HOOK__`)، تُرجع الأداة فورًا بنية فارغة و`warning` بدلاً من انتظار انتهاء مهلة RPC الكاملة.

النتيجة المتوقعة:
- لا يوجد خطأ `Not connected to any WebView`،
- استجابة صحيحة لـ `pw_eval`،
- شجرة مُرجعة (أو رسالة مُتحكَّم بها إذا لم تكن الشاشة تطبيق React).

عند فشل `connect`، تتضمن الاستجابة الآن:
- `error` مع السبب المحدد (`Reason: ...`)،
- `details` (بما في ذلك `packageName`، `socketName`، تلميح تشخيصي).

## توثيق الأدوات

يوجد التوثيق التفصيلي لكل أداة (المُعاملات، الأمثلة) في دليل `docs/tools/`:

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

عندما تكون الوثائق المترجمة غير متاحة، تعود الأداة تلقائيًا إلى الإنجليزية.

## CI

`.github/workflows/ci.yml` يعمل عند push/PR إلى `main` (مع تصفية بحسب المسارات) ويمكن أيضًا تشغيله يدويًا:
- **مهمة `test`** — `ubuntu-latest`: `npm ci`، `npm run build` (بوابات جودة Wireit)، `cargo fmt --check`، `cargo clippy`، `cargo deny check`، `cargo machete` وتشغيل واحد مُجهَّز بأدوات القياس لـ `cargo nextest` يخدم بوابة الاختبار وبوابة تغطية الأسطر بنسبة 100% معًا؛ وينضم `macos-latest` إلى المصفوفة عند وسوم الإصدار
- **مهمة `test-windows`** — `windows-2025-vs2026`: نفس البوابات، وتُتخطَّى عندما لا يمكن للتغييرات أن تؤثر في Windows (لا تغييرات في `src-tauri/` أو Cargo أو سير العمل)
- **مهمة `security-reports`** — `ubuntu-latest`: بوابة Trivy CVE مُحجِبة بالإضافة إلى تقارير JSON + HTML كقطع فنية

يؤدي الفشل في أي مهمة ثقيلة إلى إلغاء التشغيل بالكامل حتى تتوقف المهام الشقيقة فورًا بدلاً من إهدار الدقائق.
