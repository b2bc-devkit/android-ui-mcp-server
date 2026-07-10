# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | **[Polski](README.pl.md)** | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

Serwer MCP Android do automatyzacji urządzeń Android przez ADB i UIAutomator2.

Udostępnia **82 narzędzia MCP** w trzech kategoriach:

| Kategoria | Prefiks | Liczba | Opis |
|-----------|---------|--------|------|
| ADB | `adb_*` | 22 | Komunikacja z urządzeniem przez ADB (shell, install, screenshot, logcat, przekierowanie portów, WiFi itp.) |
| UI | `ui_*` | 32 | Automatyzacja interfejsu przez UIAutomator2 (click, swipe, getTree, OCR, dopasowywanie obrazów, schowek itp.) |
| Playwright | `pw_*` | 28 | Automatyzacja WebView przez Chrome DevTools Protocol (click, eval, drzewo React, scroll itp.) |

## Architektura

Każde narzędzie jest implementowane jako klasa implementująca interfejs `McpTool` (zobacz `src/tools/McpTool.ts`), zgodnie z konwencją podobną do Javy: **jedna klasa = jeden plik**, nazwa pliku = nazwa klasy (PascalCase), np. `DevicesTool.ts` → `adb_devices`.

```
src/tools/
├── McpTool.ts            # Wspólny interfejs
├── registry.ts           # Centralna rejestracja wszystkich narzędzi
├── invocationContext.ts  # Kontekst AsyncLocalStorage do logowania
├── toolProgress.ts       # Raportowanie postępu
├── adb/                  # 22 narzędzia ADB
├── ui/                   # 32 narzędzia UI
└── pw/                   # 28 narzędzi Playwright/WebView
```

### Panel administracyjny i i18n

Interfejs webowy (panel administracyjny) znajduje się w `ui/src/`. Został przebudowany na
modułową architekturę React 19 — każdy komponent, hook i util to osobny
plik z JSDoc.

```
ui/src/
├── App.tsx               # Komponent główny — łączy hooki i komponenty (~600 linii)
├── types.ts              # Współdzielone typy (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacjonalizacja (12 języków)
│   ├── index.ts          #   Agregator paczek, t(), detectLocale()
│   ├── types.ts          #   Typy Locale, LocaleOption
│   └── ui/               #   Ciągi UI (~160 kluczy × 12 języków, en = źródło prawdy)
├── hooks/                # Hooki React (każdy stan/logika w osobnym pliku)
│   ├── useSocket.ts      #   Połączenie Socket.io + zdarzenia diagnostic-snapshot/log
│   ├── useBootstrap.ts   #   Pobranie początkowe /bootstrap (TanStack Query)
│   ├── useWizard.ts      #   Stan kreatora + obsługa API (transport, parowanie, połączenie)
│   ├── useSessions.ts    #   Zarządzanie sesjami (rozłączenie, ponowne połączenie, szybkie ponowne połączenie)
│   ├── useConsole.ts     #   Auto-przewijanie konsoli + ref SimpleBar
│   ├── useConnectLookup.ts # Animacja zaniku alertu informacji connect-lookup
│   └── useTools.ts       #   Rozwijanie narzędzi + pobieranie dokumentów MD
├── components/           # Komponenty UI (jeden plik = jeden komponent)
│   ├── Header.tsx        #   Nagłówek (logo, ADB, język, motyw, przypinanie)
│   ├── InfoSection.tsx   #   Baner statusu/informacji
│   ├── SessionsList.tsx  #   Aktywne sesje + szybkie ponowne połączenie
│   ├── Wizard.tsx        #   4-etapowy kreator parowania (USB/WiFi/QR/Ręczne/Połącz)
│   ├── AgentsList.tsx    #   Agenci AI z odznakami
│   ├── ToolProgress.tsx  #   Historia wywołań z paskami postępu
│   ├── ToolsList.tsx     #   Lista narzędzi z dokumentami MD i historią
│   └── Diagnostics.tsx   #   Panel diagnostyki (konsola, faza, socket, logi)
└── utils/                # Czyste funkcje pomocnicze (bez zależności od React)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

Paczka angielska (`i18n/ui/en.ts`) jest źródłem prawdy dla kluczy UI — inne
języki dziedziczą brakujące klucze z `en` w czasie działania. Klucze są bezpieczne typowo
(`UiStrings = typeof en`), więc literówka w kluczu jest wychwytywana przez `tsc` w czasie kompilacji.

### Electron

Panel administracyjny działa w dedykowanej aplikacji **Electron** (v43) zamiast w
domyślnej przeglądarce systemu. Serwer MCP jest procesem głównym — po uruchomieniu
i wybraniu portu HTTP, uruchamia proces Electron jako odłączony
proces potomny (`stdio: 'ignore'`), który odczytuje port z pliku tymczasowego i wczytuje
`http://127.0.0.1:{port}/`. Dzięki temu stdio serwera pozostaje połączone z agentem AI
(protokół MCP), podczas gdy Electron działa niezależnie jako okno UI.

Gdy Electron nie jest dostępny (np. CI, środowiska headless), serwer
automatycznie otwiera domyślną przeglądarkę jako rozwiązanie awaryjne.

```
electron/
└── launcher.cjs        # Proces główny Electron — jedyny entry point, uruchamia serwer + otwiera dashboard
```

## Build

```
npm run build         # vite build (UI) + tsc (serwer) + knip + trivy:scan (bramy blokujące)
npm run build:ui      # tylko zbuduj paczkę panelu administracyjnego
npm run build:full    # build (taki sam jak build, zachowany dla zgodności wstecznej)
npm run knip          # samodzielny skan martwego kodu (knip)
npm run dev           # uruchom serwer w trybie dev (tsx, automatycznie uruchamia Electron)
npm start             # uruchom skompilowany serwer (node dist/index.js, automatycznie uruchamia Electron)
npm run electron      # uruchom Electron samodzielnie (łączy się z już działającym serwerem)
```

## Testy

```
npm test             # pełny zestaw (vitest run); e2e pominięte bez MCP_TEST_SERIAL
npm run test:watch   # tryb obserwacji
npm run test:coverage
npm run test:emulator  # uruchom emulator AVD i wykonaj pełne testy (e2e + agent testowy)
npm run test:device    # wybierz urządzenie rzeczywiste i wykonaj pełne testy
```

Zobacz [AGENTS.md](AGENTS.md) po szczegóły.

## Bezpieczeństwo (skan CVE Trivy)

Projekt używa [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) do uruchamiania skanera luk [Trivy](https://aquasecurity.github.io/trivy/) firmy Aqua Security. `trivy-scan` pobiera oficjalny plik binarny Trivy dla Twojego systemu operacyjnego/procesora przy pierwszym użyciu, weryfikuje jego sumę kontrolną SHA-256 i zapisuje go w katalogu pamięci podręcznej użytkownika. Nie jest wymagana ręczna instalacja.

Dostępne jest jedno zadanie `npm run trivy:scan`, konfigurowane w `trivy.yaml`.

```
npm run trivy:scan  # skan HIGH/CRITICAL (wyjście w formie tabeli); konfiguracja przez trivy.yaml
```

W CI (`.github/workflows/ci.yml`) zadanie `test` uruchamia pełny build Wireit, w tym `trivy:scan` jako bramę blokującą, a osobne zadanie `security-reports` generuje raporty JSON + HTML jako artefakty.

## Analiza martwego kodu (Knip)

Projekt używa [Knip](https://knip.dev/) do wykrywania nieużywanych plików, eksportów, zależności i typów.
Knip jest **krokiem blokującym** w `npm run build` (po `tsc`), więc jakikolwiek martwy kod nie przejdzie builda
zarówno lokalnie, jak i w CI.

```
npm run knip              # samodzielny skan (kod wyjścia 1, jeśli znaleziono problemy)
npx knip --no-exit-code   # raport bez kodu wyjścia
```

Konfiguracja znajduje się w `knip.json`. Punkty wejścia: `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(knip automatycznie wykrywa `src/index.ts` i `ui/src/main.tsx` z `package.json`/`tsconfig.json`).

## Biblioteki i narzędzia

Projekt jest budowany na nowoczesnym, zoptymalizowanym pod kątem CPU łańcuchu narzędzi. Kluczowe biblioteki i narzędzia:

| Narzędzie | Wersja | Rola |
|-----------|--------|------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Typowo-bezpieczny serwer + UI (tryb strict) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler panelu administracyjnego (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | Runner testów (jednostkowe + kontraktowe + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + formatowanie (zastępuje ESLint/Prettier, reguły `all` + nursery) |
| [Knip](https://knip.dev/) | 6.x | Analiza martwego kodu (blokujący etap builda) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Buforujący orkiestrator builda (łączy kroki `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Skan CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Electron](https://www.electronjs.org/) | 43.x | Powłoka desktopowa dla panelu administracyjnego |

Wszystkie etapy builda (`tsc`, `vite`, `knip`, `biome:check`, `trivy:scan`) są
połączone przez Wireit i uruchamiane jako jeden `npm run build` z buforowaniem i równoległym wykonaniem.

## Konfiguracja WiFi przy uruchomieniu

- Domyślnie interaktywny kreator uruchomienia WiFi **zawsze działa** przy starcie MCP i otwiera interfejs Web UI w przeglądarce.
- Można go wyłączyć jawnie za pomocą `ADB_WIFI_STARTUP_PROMPT=0` (lub `false` / `no` / `off`).
- Gdy kreator jest wyłączony (`ADB_WIFI_STARTUP_PROMPT=0`), serwer może używać zmiennych środowiskowych (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) bez otwierania interfejsu UI.

Zobacz [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) po szczegóły.

## Wybór urządzenia (`serial`)

Narzędzia wykonujące polecenia na urządzeniu obsługują opcjonalne pole `serial`.

### Zachowanie

- jeśli podasz `serial` → polecenie jest kierowane na określone urządzenie,
- jeśli pominiesz `serial` i jest dokładnie 1 `device` → serwer wybiera je automatycznie,
- jeśli pominiesz `serial` i jest więcej niż 1 `device` → serwer zwraca jasny błąd z listą numerów seryjnych i przykładem.

Przykładowy błąd:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

Uruchamia polecenie w kontekście UID aplikacji przez `run-as`.

### Parametry

- `packageName` (wymagany) — np. `com.mparted`
- `command` (wymagany) — polecenie shell wykonywane pod `run-as`
- `serial` (opcjonalny) — urządzenie docelowe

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
- aplikacja musi obsługiwać `run-as` (debuggable),
- polecenie jest wykonywane przez `sh -c` (obsługuje przekierowania, `;`, `|` itp.).

## Narzędzia WebView i Playwright/React (`pw_*`)

Narzędzia Playwright/React dla WebView działają na aktywnym połączeniu CDP.

### Obsługa połączenia

- jeśli nie ma aktywnego połączenia i wykryto dokładnie **1** WebView → połączenie jest nawiązywane automatycznie,
- jeśli wykryto **więcej niż 1** WebView → musisz określić `packageName` (działa we wszystkich narzędziach `pw_*`, np. `pw_getReactTree`, `pw_click`) lub ręcznie użyć `ui_webview` z poleceniem `connect`,
- jeśli nie wykryto żadnego WebView → upewnij się, że ekran WebView jest widoczny i `webContentsDebuggingEnabled=true`.

### Równoległe wywołania `pw_*`

- żądania `pw_*` są serializowane w ramach sesji kontrolera, aby uniknąć wyścigów RPC przy równoległych wywołaniach (np. `pw_eval` + `pw_getReactTree`).
- Czas oczekiwania na miejsce w kolejce można zmienić przez `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (domyślnie `20000`).

### Scenariusz dymny (WebView + `pw_*`)

Poniższa sekwencja pozwala szybko zweryfikować, czy kanał CDP i narzędzia `pw_*` działają poprawnie.

1) Wylistuj dostępne WebView

```json
{
	"command": "list"
}
```

2) (Opcjonalnie) jawne połączenie, gdy dostępnych jest wiele WebView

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

4) Test drzewa React

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Uwaga: `pw_getReactTree` posiada teraz szybki test wstępny. Gdy bieżący WebView nie ma hooka React (`__REACT_DEVTOOLS_GLOBAL_HOOK__`), narzędzie natychmiast zwraca pustą strukturę i `warning` zamiast czekać na pełny timeout RPC.

Oczekiwany wynik:
- brak błędu `Not connected to any WebView`,
- poprawna odpowiedź dla `pw_eval`,
- zwrócone drzewo (lub kontrolowany komunikat, jeśli ekran nie jest aplikacją React).

Przy nieudanym `connect`, odpowiedź zawiera teraz:
- `error` z konkretnym powodem (`Reason: ...`),
- `details` (w tym `packageName`, `socketName`, wskazówkę diagnostyczną).

## Dokumentacja narzędzi

Szczegółowa dokumentacja każdego narzędzia (parametry, przykłady) znajduje się w katalogu `docs/tools/`:

- `docs/tools/ar/` — dokumentacja w języku arabskim
- `docs/tools/de/` — dokumentacja w języku niemieckim

## CI

`.github/workflows/ci.yml` uruchamia się przy push/PR do `main`, zarówno na `ubuntu-latest`, jak i `windows-latest`:
- `npm ci && npm run build && npm run test:coverage`
- Osobne zadanie `security-scan` uruchamia skan CVE Trivy (HIGH/CRITICAL, `--ignore-unfixed`)
