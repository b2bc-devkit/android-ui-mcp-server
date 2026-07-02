# android-ui-mcp-server

Android MCP Server do automatyzacji urządzeń Android przez ADB i UIAutomator2.

Dostarcza **82 narzędzia MCP** w trzech kategoriach:

| Kategoria | Prefix | Liczba | Opis |
|-----------|--------|--------|------|
| ADB | `adb_*` | 22 | Komunikacja z urządzeniem przez ADB (shell, install, screenshot, logcat, port forwarding, WiFi, etc.) |
| UI | `ui_*` | 32 | Automatyzacja UI przez UIAutomator2 (click, swipe, getTree, OCR, image matching, clipboard, etc.) |
| Playwright | `pw_*` | 28 | Automatyzacja WebView przez Chrome DevTools Protocol (click, eval, React tree, scroll, etc.) |

## Architektura

Każde narzędzie jest implementowane jako klasa implementująca interfejs `McpTool` (zob. `src/tools/McpTool.ts`), według konwencji Java-like: ** jedna klasa = jeden plik**, nazwa pliku = nazwa klasy (PascalCase), np. `DevicesTool.ts` → `adb_devices`.

```
src/tools/
├── McpTool.ts            # Wspólny interfejs
├── registry.ts           # Centralna rejestracja wszystkich narzędzi
├── invocationContext.ts  # AsyncLocalStorage context dla logowania
├── toolProgress.ts       # Reporting postępu
├── adb/                  # 22 narzędzi ADB
├── ui/                   # 32 narzędzia UI
└── pw/                   # 28 narzędzi Playwright/WebView
```

### Admin UI i i18n

Interfejs webowy (panel administracyjny) znajduje się w `ui/src/`. Został przebudowany na
modułową architekturę React 19 — każdy komponent, hook i util to osobny plik z JSDoc.

```
ui/src/
├── App.tsx               # Root component — łączy hooki i komponenty (~600 linii)
├── types.ts              # Wspólne typy (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacjonalizacja (12 języków)
│   ├── index.ts          #   Agregacja bundli, t(), detectLocale()
│   ├── types.ts          #   Typy Locale, LocaleOption
│   └── ui/               #   Stringi interfejsu (~160 kluczy × 12 języków, en = source of truth)
├── hooks/                # React hooki (każdy stan/logika w osobnym pliku)
│   ├── useSocket.ts      #   Socket.io connection + diagnostic-snapshot/log events
│   ├── useBootstrap.ts   #   Initial /bootstrap fetch (TanStack Query)
│   ├── useWizard.ts      #   Wizard state + API handlers (transport, pairing, connect)
│   ├── useSessions.ts    #   Session management (disconnect, reconnect, quick-reconnect)
│   ├── useConsole.ts     #   Console auto-scroll + SimpleBar ref
│   ├── useConnectLookup.ts # Connect-lookup info alert fade animation
│   └── useTools.ts       #   Tool expansion + MD docs fetch
├── components/           # Komponenty UI (jeden plik = jeden komponent)
│   ├── Header.tsx        #   Nagłówek (logo, ADB, język, motyw, pin)
│   ├── InfoSection.tsx   #   Status/info banner
│   ├── SessionsList.tsx  #   Aktywne sesje + quick reconnect
│   ├── Wizard.tsx        #   4-krokowy kreator parowania (USB/WiFi/QR/Manual/Connect)
│   ├── AgentsList.tsx    #   Agenci AI z badge'ami
│   ├── ToolProgress.tsx  #   Historia wywołań z progress bar'ami
│   ├── ToolsList.tsx     #   Lista narzędzi z MD docs i historią
│   └── Diagnostics.tsx   #   Panel diagnostyki (console, phase, socket, logi)
└── utils/                # Pure funkcje pomocnicze (bez zależności React)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

Angielski bundle (`i18n/ui/en.ts`) jest źródłem prawdy dla kluczy UI — pozostałe języki
dziedziczą brakujące klucze z `en` w runtime. Klucze są type-safe (`UiStrings = typeof en`),
więc literówka w kluczu wychwycona jest już przez `tsc`.

### Electron

Panel administracyjny uruchamia się w dedykowanej aplikacji **Electron** (v43)
zamiast w domyślnej przeglądarce. Serwer MCP jest procesem głównym — po
uruchomieniu i wybraniu portu HTTP, spawnuje proces Electron jako detached
child (`stdio: 'ignore'`), który czyta port z pliku tymczasowego i ładuje
`http://127.0.0.1:{port}/`. Dzięki temu stdio serwera pozostaje połączone
z agentem AI (protokół MCP), a Electron działa niezależnie jako okno UI.

Gdy Electron nie jest dostępny (np. CI, środowisko headless), serwer
automatycznie otwiera domyślną przeglądarkę jako fallback.

```
electron/
└── main.cjs            # Electron main process — thin UI shell, czyta port z pliku
```

## Build

```
npm run build         # vite build (UI) + tsc (server) + knip (dead-code scan, blokujący)
npm run build:ui      # only build the admin UI bundle
npm run build:full    # build + Trivy CVE vulnerability scan
npm run knip          # samodzielny skan martwego kodu (knip)
npm run dev           # uruchamia serwer w trybie developerskim (tsx, auto-spawn Electron)
npm start             # uruchamia skompilowany serwer (node dist/index.js, auto-spawn Electron)
npm run electron      # uruchamia sam Electron (łączy się z już działającym serwerem)
```

## Testy

```
npm test             # pełny suite (vitest run); e2e pominięte bez MCP_TEST_SERIAL
npm run test:watch   # tryb watch
npm run test:coverage
npm run test:emulator  # uruchom emulator AVD i pełne testy (e2e + test agent)
npm run test:device    # wybierz realne urządzenie i uruchom pełne testy
```

Szczegóły w [AGENTS.md](AGENTS.md).

## Bezpieczeństwo (Trivy CVE scan)

Projekt używa [Trivy](https://aquasecurity.github.io/trivy/) do skanowania zależności npm pod kątem znanych CVE.
Jeśli Trivy nie jest na PATH, skrypt `scripts/trivyScan.mjs` automatycznie pobiera najnowszą wersję z
[GitHub Releases](https://github.com/aquasecurity/trivy/releases/latest/) do `build/trivy/` (katalog gitignored).

```
npm run security:scan        # skan HIGH/CRITICAL (output tabelaryczny)
npm run security:scan:json   # raport JSON → trivy-report.json
npm run security:scan:html   # raport HTML → trivy-report.html
```

W CI (`.github/workflows/ci.yml`) job `security-scan` uruchamia Trivy automatycznie przy każdym push/PR do `main`.

## Analiza martwego kodu (Knip)

Projekt używa [Knip](https://knip.dev/) do wykrywania nieużywanych plików, eksportów, zależności i typów.
Knip jest **blokującym krokiem** w `npm run build` (po `tsc`), więc każdy martwy kod zawiedzie build
lokalnie i w CI.

```
npm run knip              # samodzielny skan (exit code 1 jeśli znaleziono)
npx knip --no-exit-code   # raport bez exit code
```

Konfiguracja w `knip.json`. Punkty wejścia: `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(knip auto-detekuje `src/index.ts` i `ui/src/main.tsx` z `package.json`/`tsconfig.json`).

## Startup WiFi setup

- Domyślnie interaktywny startup wizard WiFi **uruchamia się zawsze** przy starcie MCP i otwiera Web UI w przeglądarce.
- Możesz go wyłączyć jawnie przez `ADB_WIFI_STARTUP_PROMPT=0` (lub `false` / `no` / `off`).
- Gdy wizard jest wyłączony (`ADB_WIFI_STARTUP_PROMPT=0`), serwer może użyć wartości środowiskowych (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) bez otwierania UI.

Szczegóły w [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md).

## Wybór urządzenia (`serial`)

Narzędzia wykonujące komendy na urządzeniu wspierają opcjonalne pole `serial`.

### Zachowanie

- jeśli podasz `serial` → komenda idzie na wskazane urządzenie,
- jeśli `serial` nie podasz i jest dokładnie 1 urządzenie `device` → serwer wybierze je automatycznie,
- jeśli `serial` nie podasz i jest >1 urządzenie `device` → serwer zwróci czytelny błąd z listą seriali i przykładem.

Przykładowy błąd:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

Uruchamia komendę w kontekście UID aplikacji przez `run-as`.

### Parametry

- `packageName` (required) — np. `com.mparted`
- `command` (required) — komenda shell wykonywana pod `run-as`
- `serial` (optional) — docelowe urządzenie

### Przykład użycia

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
}
```

### Wymagania `run-as`

- aplikacja musi być zainstalowana,
- aplikacja musi wspierać `run-as` (debuggable),
- komenda wykonywana jest przez `sh -c` (wspiera redirekcje, `;`, `|`, itp.).

## WebView i Playwright/React tools (`pw_*`)

Narzędzia Playwright/React dla WebView działają na aktywnym połączeniu CDP.

### Zachowanie połączenia

- jeśli nie ma aktywnego połączenia i wykryto **dokładnie 1** WebView → połączenie zostanie zestawione automatycznie,
- jeśli wykryto **więcej niż 1** WebView → trzeba wskazać `packageName` (działa we wszystkich narzędziach `pw_*`, np. `pw_getReactTree`, `pw_click`) albo ręcznie użyć `ui_webview` z komendą `connect`,
- jeśli nie wykryto żadnego WebView → upewnij się, że ekran WebView jest widoczny i `webContentsDebuggingEnabled=true`.

### Równoległe wywołania `pw_*`

- Żądania `pw_*` są serializowane per sesja kontrolera, aby uniknąć wyścigów RPC przy równoległych callach (np. `pw_eval` + `pw_getReactTree`).
- Czas oczekiwania na slot kolejki można zmienić przez `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (domyślnie `20000`).

### Smoke scenario (WebView + `pw_*`)

Poniższa sekwencja pozwala szybko zweryfikować, że kanał CDP i narzędzia `pw_*` działają poprawnie.

1) Lista dostępnych WebView

```json
{
	"command": "list"
}
```

2) (Opcjonalnie) jawne połączenie przy wielu WebView

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) Prosty test JS w WebView

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) Test React tree

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Uwaga: `pw_getReactTree` ma teraz szybki preflight. Gdy w aktualnym WebView nie ma hooka React (`__REACT_DEVTOOLS_GLOBAL_HOOK__`), narzędzie zwróci od razu pustą strukturę i `warning` zamiast czekać na pełny timeout RPC.

Oczekiwany rezultat:
- brak błędu `Not connected to any WebView`,
- poprawna odpowiedź dla `pw_eval`,
- zwrócone drzewo (lub kontrolowany komunikat, jeśli ekran nie jest aplikacją React).

W przypadku nieudanego połączenia `connect` odpowiedź zawiera teraz:
- `error` z konkretną przyczyną (`Reason: ...`),
- `details` (m.in. `packageName`, `socketName`, hint diagnostyczny).

## Dokumentacja narzędzi

Szczegółowa dokumentacja każdego narzędzia (parametry, przykłady) w katalogu `docs/tools/`:

- `docs/tools/ar/` — dokumentacja w języku arabskim
- `docs/tools/de/` — dokumentacja w języku niemieckim

## CI

`.github/workflows/ci.yml` uruchamia się przy push/PR do `main`, na `ubuntu-latest` i `windows-latest`:
- `npm ci && npm run build && npm run test:coverage`
- Osobny job `security-scan` uruchamia Trivy CVE scan (HIGH/CRITICAL, `--ignore-unfixed`)
