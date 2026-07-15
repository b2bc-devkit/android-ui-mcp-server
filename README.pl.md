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

**100% backend w Rust.** Każde narzędzie to struktura implementująca trait `McpTool` (zobacz `crates/mcp-server/src/tools/mcp_tool.rs`), zgodnie z konwencją: **jedna struktura = jeden plik**, nazwa pliku = nazwa narzędzia (snake_case), np. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # Wspólny trait
├── registry.rs           # Centralna rejestracja wszystkich narzędzi
├── adb/                  # 22 narzędzia ADB
├── ui/                   # 32 narzędzia UI
└── pw/                   # 28 narzędzi Playwright/WebView
```

Serwer (`android-mcp-server`) uruchamia jednocześnie transport stdio MCP (dla agentów AI) oraz serwer HTTP admin UI (axum + Socket.io).

### Panel administracyjny i i18n

Interfejs webowy (panel administracyjny) znajduje się w `ui/src/`. Jest to frontend React 19 serwowany przez serwer HTTP w Rust.

```
ui/src/
├── App.tsx               # Komponent główny — łączy hooki i komponenty
├── types.ts              # Współdzielone typy (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacjonalizacja (12 języków)
│   ├── index.ts          #   Agregator paczek, t(), detectLocale()
│   ├── types.ts          #   Typy Locale, LocaleOption
│   └── ui/               #   Ciągi UI (~160 kluczy × 12 języków, en = źródło prawdy)
├── hooks/                # Hooki React (każdy stan/logika w osobnym pliku)
├── components/           # Komponenty UI (jeden plik = jeden komponent)
└── utils/                # Czyste funkcje pomocnicze (bez zależności od React)
```

### Aplikacja desktopowa Tauri

Panel administracyjny działa w aplikacji desktopowej **Tauri** (zastępuje dawną aplikację Electron). Aplikacja Tauri uruchamia serwer HTTP w tle i otwiera okno WebView. Klienci AI uruchamiają bezpośrednio binarię `android-mcp-server` dla transportu stdio.

## Build

```
npm run build         # vite build (UI) + biome:check (lint) + trivy:scan (bramy blokujące)
npm run build:ui      # tylko zbuduj paczkę panelu administracyjnego
npm run build:rust    # cargo build --release -p mcp-server (backend Rust)
npm run build:tauri   # cargo build --release -p android-ui-mcp-server-app (aplikacja Tauri)
npm run dev           # uruchom serwer w trybie dev (cargo run -p mcp-server)
npm start             # to samo co dev (cargo run -p mcp-server)
```

## Testy

```
cargo test -p mcp-server    # testy jednostkowe Rust
cargo test -p mcp-common    # testy współdzielonego crate'a
cargo clippy -p mcp-server  # lint (bramy pedantic/nursery)
```

Zobacz [AGENTS.md](AGENTS.md) po szczegóły.

## Bezpieczeństwo (skan CVE Trivy)

Projekt używa [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) do uruchamiania skanera luk [Trivy](https://aquasecurity.github.io/trivy/) firmy Aqua Security. `trivy-scan` pobiera oficjalny plik binarny Trivy dla Twojego systemu operacyjnego/procesora przy pierwszym użyciu, weryfikuje jego sumę kontrolną SHA-256 i zapisuje go w katalogu pamięci podręcznej użytkownika. Nie jest wymagana ręczna instalacja.

```
npm run trivy:scan  # skan HIGH/CRITICAL (wyjście w formie tabeli); konfiguracja przez trivy.yaml
```

W CI (`.github/workflows/ci.yml`) zadanie `test` uruchamia pełny build Wireit, w tym `trivy:scan` jako bramę blokującą, plus `cargo check` i `cargo clippy`. Osobne zadanie `security-reports` generuje raporty JSON + HTML jako artefakty.

## Biblioteki i narzędzia

Projekt jest budowany na nowoczesnym łańcuchu narzędzi. Kluczowe biblioteki i narzędzia:

| Narzędzie | Wersja | Rola |
|-----------|--------|------|
| [Rust](https://www.rust-lang.org/) | stable | Serwer backend (82 narzędzia MCP, HTTP, stdio, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Tylko frontend UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler panelu administracyjnego |
| [Biome](https://biomejs.dev/) | 2.x | Lint + formatowanie (zastępuje ESLint/Prettier, reguły `all` + nursery) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Buforujący orkiestrator builda (łączy kroki `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Skan CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Powłoka desktopowa panelu administracyjnego (zastępuje Electron) |

Etapy builda (`vite`, `biome:check`, `trivy:scan`) są połączone przez Wireit i uruchamiane jako jeden `npm run build` z buforowaniem. Rust jest weryfikowany przez `cargo check` i `cargo clippy`.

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
