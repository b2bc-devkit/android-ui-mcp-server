# android-ui-mcp-server

<!-- LANG_NAV_START -->
**[العربية](README.ar.md)** | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

خادم Android MCP لأتمتة أجهزة Android عبر ADB و UIAutomator2.

يوفّر **82 أداة MCP** في ثلاث فئات:

| الفئة | البادئة | العدد | الوصف |
|--------|--------|-------|-------------|
| ADB | `adb_*` | 22 | الاتصال بالأجهزة عبر ADB (shell، التثبيت، لقطة الشاشة، logcat، إعادة توجيه المنافذ، WiFi، إلخ) |
| UI | `ui_*` | 32 | أتمتة واجهة المستخدم عبر UIAutomator2 (النقر، السحب، getTree، OCR، مطابقة الصور، الحافظة، إلخ) |
| Playwright | `pw_*` | 28 | أتمتة WebView عبر Chrome DevTools Protocol (النقر، eval، شجرة React، التمرير، إلخ) |

## البنية

كل أداة مُنفَّذة كصنف (class) يُطبِّق واجهة `McpTool` (انظر `src/tools/McpTool.ts`)، باتباع اصطلاح شبيه بـ Java: **صنف واحد = ملف واحد**، اسم الملف = اسم الصنف (PascalCase)، مثال: `DevicesTool.ts` ← `adb_devices`.

```
src/tools/
├── McpTool.ts            # الواجهة المشتركة
├── registry.ts           # التسجيل المركزي لجميع الأدوات
├── invocationContext.ts  # سياق AsyncLocalStorage للتسجيل
├── toolProgress.ts       # الإبلاغ عن التقدّم
├── adb/                  # 22 أداة ADB
├── ui/                   # 32 أداة UI
└── pw/                   # 28 أداة Playwright/WebView
```

### واجهة الإدارة و i18n

توجد واجهة الويب (لوحة الإدارة) في `ui/src/`. وقد أُعيد بناؤها على
بنية React 19 معيارية — كل مكوّن (component) وخطّاف (hook) ودالة مساعدة (util)
في ملف منفصل مع JSDoc.

```
ui/src/
├── App.tsx               # المكوّن الجذري — يربط الخطّافات والمكوّنات (~600 سطر)
├── types.ts              # الأنواع المشتركة (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # التدويل (12 لغة)
│   ├── index.ts          #   مجمّع الحزم، t()، detectLocale()
│   ├── types.ts          #   أنواع Locale, LocaleOption
│   └── ui/               #   سلاسل واجهة المستخدم (~160 مفتاح × 12 لغة، en = المصدر المرجعي)
├── hooks/                # خطّافات React (كل حالة/منطق في ملف منفصل)
│   ├── useSocket.ts      #   اتصال Socket.io + أحداث diagnostic-snapshot/log
│   ├── useBootstrap.ts   #   جلب /bootstrap الأولي (TanStack Query)
│   ├── useWizard.ts      #   حالة المعالج + معالجات API (النقل، الاقتران، الاتصال)
│   ├── useSessions.ts    #   إدارة الجلسات (قطع الاتصال، إعادة الاتصال، إعادة الاتصال السريع)
│   ├── useConsole.ts     #   تمرير تلقائي للوحدة الطرفية + مرجع SimpleBar
│   ├── useConnectLookup.ts # حركة تلاشِي تنبيه معلومات connect-lookup
│   └── useTools.ts       #   توسيع الأدوات + جلب توثيق MD
├── components/           # مكوّنات واجهة المستخدم (ملف واحد = مكوّن واحد)
│   ├── Header.tsx        #   الترويسة (الشعار، ADB، اللغة، السمة، التثبيت)
│   ├── InfoSection.tsx   #   لافتة الحالة/المعلومات
│   ├── SessionsList.tsx  #   الجلسات النشطة + إعادة الاتصال السريع
│   ├── Wizard.tsx        #   معالج اقتران من 4 خطوات (USB/WiFi/QR/يدوي/اتصال)
│   ├── AgentsList.tsx    #   وكلاء الذكاء الاصطناعي مع شارات
│   ├── ToolProgress.tsx  #   سجلّ الاستدعاءات مع أشرطة التقدّم
│   ├── ToolsList.tsx     #   قائمة الأدوات مع توثيق MD والسجلّ
│   └── Diagnostics.tsx   #   لوحة التشخيص (الوحدة الطرفية، الطور، socket، السجلّات)
└── utils/                # دوال مساعدة نقية (بدون اعتماد على React)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

حزمة الإنجليزية (`i18n/ui/en.ts`) هي المصدر المرجعي لمفاتيح واجهة المستخدم —
بقية اللغات ترث المفاتيح المفقودة من `en` أثناء التشغيل. المفاتيح آمنة نوعيًا
(`UiStrings = typeof en`)، لذا فإن أي خطأ إملائي في مفتاح يُكتشف بواسطة `tsc`
أثناء وقت الترجمة.

### Electron

تعمل لوحة الإدارة في تطبيق **Electron** مخصص (الإصدار 43) بدلاً من
المتصفح الافتراضي للنظام. خادم MCP هو العملية الرئيسية — بعد بدء التشغيل
واختيار منفذ HTTP، يقوم بإطلاق عملية Electron كعملية فرعية منفصلة
(`stdio: 'ignore'`)، والتي تقرأ المنفذ من ملف مؤقت وتحمّل
`http://127.0.0.1:{port}/`. يبقي هذا stdio الخاص بالخادم متصلًا بوكيل
الذكاء الاصطناعي (بروتوكول MCP)، بينما يعمل Electron بشكل مستقل كنافذة واجهة.

عندما لا يكون Electron متاحًا (مثلًا في CI أو البيئات بلا واجهة)، يقوم الخادم
بفتح المتصفح الافتراضي تلقائيًا كبديل.

```
electron/
└── launcher.cjs        # العملية الرئيسية لـ Electron — نقطة الدخول الوحيدة، يشغل الخادم + يفتح لوحة التحكم
```

## البناء

```
npm run build         # بناء vite (واجهة المستخدم) + tsc (الخادم) + knip + trivy:scan (بوابات مُحجِبة)
npm run build:ui      # بناء حزمة واجهة الإدارة فقط
npm run build:full    # بناء (نفس build، مُحافَظ عليه للتوافقية الرجعية)
npm run knip          # فحص مستقل للكود غير المستخدم (knip)
npm run dev           # تشغيل الخادم في وضع التطوير (tsx، إطلاق تلقائي لـ Electron)
npm start             # تشغيل الخادم المُترجم (node dist/index.js، إطلاق تلقائي لـ Electron)
npm run electron      # تشغيل Electron بشكل مستقل (يتصل بخادم قيد التشغيل بالفعل)
```

## الاختبارات

```
npm test             # المجموعة الكاملة (vitest run)؛ تُتخطى اختبارات e2e بدون MCP_TEST_SERIAL
npm run test:watch   # وضع المراقبة
npm run test:coverage
npm run test:emulator  # تشغيل محاكي AVD وتنفيذ الاختبارات الكاملة (e2e + وكيل الاختبار)
npm run test:device    # اختيار جهاز حقيقي وتنفيذ الاختبارات الكاملة
```

انظر [AGENTS.md](AGENTS.md) للاطلاع على التفاصيل.

## الأمان (فحص Trivy CVE)

يستخدم المشروع [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) لتشغيل ماسح ثغرات [Trivy](https://aquasecurity.github.io/trivy/) الخاص بـ Aqua Security. يقوم `trivy-scan` بتنزيل الثنائي الرسمي لـ Trivy المناسب لنظام التشغيل/المعالج عند الاستخدام الأول، والتحقق من checksum SHA-256 الخاص به، وتخزينه مؤقتًا في دليل ذاكرة التخزين المؤقت للمستخدم. لا يلزم التثبيت اليدوي.

توجد مهمة واحدة `npm run trivy:scan`، يتم تكوينها عبر `trivy.yaml`.

```
npm run trivy:scan  # فحص HIGH/CRITICAL (إخراج جدولي); مُكوّن عبر trivy.yaml
```

في CI (`.github/workflows/ci.yml`)، تُشغّل مهمة `test` البناء الكامل لـ Wireit بما في ذلك `trivy:scan` كبوابة مُحجِبة، وتُنشئ مهمة `security-reports` منفصلة تقارير JSON + HTML كمخرجات (artefacts).

## تحليل الكود غير المستخدم (Knip)

يستخدم المشروع [Knip](https://knip.dev/) للكشف عن الملفات والتصديرات والتبعيات والأنواع غير المستخدمة.
Knip هو **خطوة مُحجِبة** في `npm run build` (بعد `tsc`)، لذا فإن أي كود غير مستخدم سيفشل البناء
محليًا وفي CI على حدٍّ سواء.

```
npm run knip              # فحص مستقل (رمز خروج 1 إذا وُجدت مشاكل)
npx knip --no-exit-code   # تقرير بدون رمز خروج
```

يوجد الإعداد في `knip.json`. نقاط الدخول: `scripts/*.mjs`، `ui/src/App.tsx`، `tests/**/*.test.ts`
(يكتشف knip تلقائيًا `src/index.ts` و `ui/src/main.tsx` من `package.json`/`tsconfig.json`).

## المكتبات والأدوات

يبنى المشروع على سلسلة أدوات حديثة ومُحسّنة لوحدة المعالجة المركزية. المكتبات والأدوات الرئيسية:

| الأداة | الإصدار | الدور |
|-------|---------|------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | خادم + واجهة بآمان الأنواع (الوضع الصارم) |
| [Vite](https://vitejs.dev/) | 8.x | حزم واجهة الإدارة (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | مشغّل الاختبارات (وحدة + عقد + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + تنسيق (يحل محل ESLint/Prettier، قواعد `all` + nursery) |
| [Knip](https://knip.dev/) | 6.x | تحليل الكود الميت (خطوة بناء حاجبة) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | منسّق بناء مع تخزين مؤقت (يربط خطوات `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | فحص CVE عالي/حرج (غلاف `@b2bc-devkit/trivy-scan`) |
| [Electron](https://www.electronjs.org/) | 43.x | سطح مكتب للوحة الإدارة |

جميع خطوات البناء (`tsc`، `vite`، `knip`، `biome:check`، `trivy:scan`)
متصلة عبر Wireit وتُنفّذ كأمر `npm run build` واحد مع التخزين المؤقت والتنفيذ المتوازي.

## إعداد WiFi عند بدء التشغيل

- افتراضيًا، يعمل معالج WiFi التفاعلي عند بدء التشغيل **دائمًا** عند بدء MCP ويفتح واجهة الويب في متصفح.
- يمكنك تعطيله صراحةً باستخدام `ADB_WIFI_STARTUP_PROMPT=0` (أو `false` / `no` / `off`).
- عند تعطيل المعالج (`ADB_WIFI_STARTUP_PROMPT=0`)، يمكن للخادم استخدام متغيرات البيئة (`ADB_WIFI_PAIRING_*`، `ADB_WIFI_CONNECT_*`) دون فتح الواجهة.

انظر [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) للاطلاع على التفاصيل.

## اختيار الجهاز (`serial`)

تدعم الأدوات التي تُنفّذ أوامر على جهاز حقل `serial` اختياري.

### السلوك

- إذا قدّمت `serial` ← يستهدف الأمر الجهاز المحدد،
- إذا حذفت `serial` وكان هناك جهاز `device` واحد بالضبط ← يختاره الخادم تلقائيًا،
- إذا حذفت `serial` وكان هناك أكثر من جهاز `device` واحد ← يُرجع الخادم خطأً واضحًا مع قائمة بالأرقام التسلسلية ومثال.

مثال على الخطأ:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

يُشغّل أمرًا في سياق UID الخاص بالتطبيق عبر `run-as`.

### المُعاملات

- `packageName` (مطلوب) — مثلًا `com.mparted`
- `command` (مطلوب) — أمر shell يُنفَّذ تحت `run-as`
- `serial` (اختياري) — الجهاز المستهدف

### مثال على الاستخدام

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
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
- يمكن تغيير وقت انتظار خانة الطابور عبر `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (الافتراضي `20000`).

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

- `docs/tools/ar/` — التوثيق باللغة العربية
- `docs/tools/de/` — التوثيق باللغة الألمانية

## CI

يعمل `.github/workflows/ci.yml` عند push/PR إلى `main`، على كلٍّ من `ubuntu-latest` و `windows-latest`:
- `npm ci && npm run build && npm run test:coverage`
- مهمة `security-scan` منفصلة تُشغّل فحص Trivy CVE (HIGH/CRITICAL، `--ignore-unfixed`)
