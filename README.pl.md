# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | **[Polski](README.pl.md)** | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

Serwer MCP Android do automatyzacji urządzeń Android przez ADB i UIAutomator2.

Udostępnia **83 narzędzia MCP** w czterech kategoriach:

| Kategoria | Prefiks | Liczba | Opis |
|-----------|---------|--------|------|
| ADB | `adb_*` | 22 | Komunikacja z urządzeniem przez ADB (shell, install, screenshot, logcat, przekierowanie portów, WiFi itp.) |
| UI | `ui_*` | 32 | Automatyzacja interfejsu przez UIAutomator2 (click, swipe, getTree, OCR, dopasowywanie obrazów, schowek itp.) |
| Playwright | `pw_*` | 28 | Automatyzacja WebView przez Chrome DevTools Protocol (click, eval, drzewo React, scroll itp.) |
| Diagnostics | `diag_*` | 1 | Samodiagnostyka serwera MCP (odczyt wewnętrznych logów serwera — ten sam strumień co w panelu Diagnostyka) |

## Architektura

**100% backend w Rust.** Każde narzędzie to struktura implementująca trait `McpTool` (zobacz `crates/mcp-server/src/tools/registry.rs`), zgodnie z konwencją: **jedna struktura = jeden plik**, nazwa pliku = nazwa narzędzia (snake_case), np. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── registry.rs           # Centralna rejestracja wszystkich narzędzi
├── adb/                  # 22 narzędzia ADB
├── ui/                   # 32 narzędzia UI
└── pw/                   # 28 narzędzi Playwright/WebView
```

Aplikacja to **natywna aplikacja desktopowa Tauri v2** — jeden proces, który posiada cały stan backendu (listener MCP, ADB, cache emulatora, scrcpy, diagnostyka, rejestr narzędzi). Klienci AI uruchamiają malutki binarny `android-mcp-proxy`, który łączy stdio ↔ uwierzytelniony localhost TCP z hostem Tauri. Frontend React komunikuje się z backendem wyłącznie przez natywne IPC Tauri (`invoke` + `Channel<UiEvent>`) — bez serwera HTTP, bez Socket.IO, bez WebSocket przeglądarki.

### Panel administracyjny i i18n

Interfejs webowy (panel administracyjny) znajduje się w `ui/src/`. Jest to frontend React 19 ładowany przez WebView Tauri i komunikujący się z backendem Rust przez natywne IPC.

```
ui/src/
├── App.tsx               # Komponent główny — łączy hooki i komponenty
├── nativeClient.ts       # Single import point for @tauri-apps/api (invoke + Channel)
├── types.ts              # Współdzielone typy (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacjonalizacja (12 języków)
│   ├── index.ts          #   Agregator paczek, t(), detectLocale()
│   ├── types.ts          #   Typy Locale, LocaleOption
│   └── ui/               #   Ciągi UI (~430 kluczy × 12 języków, en = źródło prawdy)
├── hooks/                # Hooki React (każdy stan/logika w osobnym pliku)
│   └── useUiEvents.ts      #   Subscribes to Channel<UiEvent> + gap detection → resync
├── components/           # Komponenty UI (jeden plik = jeden komponent)
│   └── LivePreviewSection.tsx # Native Channel<Vec<u8>> live preview (no WebSocket)
└── utils/                # Czyste funkcje pomocnicze (bez zależności od React)
```

### Aplikacja desktopowa Tauri

Panel administracyjny działa w aplikacji desktopowej **Tauri v2**. Aplikacja Tauri JEST backendem — uruchamia listener MCP TCP, posiada cały współdzielony stan (`AppRuntime`) i serwuje frontend React przez natywne WebView Tauri. Klienci AI uruchamiają `android-mcp-proxy` (mały most stdio ↔ TCP), który łączy się z listenerem MCP aplikacji Tauri przez uwierzytelniony localhost TCP. Zobacz [ARCHITECTURE.md](ARCHITECTURE.md) po szczegóły.

## Instalacja

### macOS (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # opcjonalnie: autostart przy logowaniu
```

Formuła instaluje aplikację zasobnikową `android-ui-mcp-server` oraz
most MCP `android-mcp-proxy` jako samodzielne uniwersalne pliki
binarne — bez pakietu `.app`. Dystrybucja celowo unika casków:
Homebrew przenosi atrybuty kwarantanny macOS na pliki wykonywalne
instalowane przez caski, przez co niepodpisane pliki binarne
zawieszały się przy bezpośrednim uruchamianiu (w tym
`android-mcp-proxy` uruchamiany przez klientów AI). Pliki binarne
instalowane przez formułę nie są objęte kwarantanną. Migrujesz
z wycofanego caska? Najpierw uruchom
`brew uninstall --cask android-ui-mcp-server`, a następnie zainstaluj
formułę jak powyżej.

**Uprawnienie sieci lokalnej.** Debugowanie bezprzewodowe wymaga dostępu do sieci LAN, a macOS przypisuje każde połączenie — w tym nawiązywane przez serwer ADB spawnowany przez aplikację — do tożsamości aplikacji. Binarka ma tożsamość bundla osadzoną w pliku wykonywalnym, więc przy pierwszym kontakcie z siecią macOS może pokazać prompt „chce uzyskać dostęp do urządzeń w sieci lokalnej”. Zatwierdź go raz — uprawnienie jest kluczowane identyfikatorem bundla i przetrwa aktualizacje menedżera pakietów. Jeśli prompt został odrzucony lub zamknięty, parowanie i łączenie po cichu kończą się błędem „No route to host” — włącz aplikację ponownie w Ustawieniach systemowych → Prywatność i bezpieczeństwo → Sieć lokalna.

### Windows (Scoop)

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

Pakiet instaluje `android-ui-mcp-server.exe` i `android-mcp-proxy.exe`
obok siebie oraz tworzy skrót w Menu Start do aplikacji zasobnikowej.
Wymagany jest WebView2 Runtime, preinstalowany w systemie Windows 11
oraz w większości aktualnych systemów Windows 10.
Pierwsze połączenie klienta MCP automatycznie uruchamia aplikację zasobnikową, jeśli nie jest już uruchomiona; skrót w Menu Start służy wyłącznie do ręcznego otwarcia panelu.
Pakiet jest zaindeksowany w serwisie [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false).

### Linux (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # opcjonalnie: autostart przy logowaniu
```

Ta sama formuła Homebrew obsługuje macOS i Linux. Binarki linkują systemowe
biblioteki GTK/WebKit, więc najpierw zainstaluj je menedżerem pakietów swojej
dystrybucji — Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, Fedora:
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`. Na Linuxie
`brew services` rejestruje jednostkę użytkownika systemd.

## Aktualizacje i dezinstalacja

Aplikacja dba o swoją aktualność za pomocą menedżera pakietów, który
ją zainstalował. Górny pasek pokazuje zainstalowaną wersję jako mały
chip; najechanie na niego odsłania szczegóły aktualizacji. Gdy
publikowane jest nowe wydanie, aplikacja pobiera je i przygotowuje
w tle, a chip zamienia się w przycisk
**Uruchom ponownie, aby zaktualizować**.

- **macOS/Linux:** sprawdzenie odświeża repozytorium tap Homebrew i uruchamia
  `brew upgrade`, gdy aplikacja nadal działa, więc restart do nowej wersji
  jest natychmiastowy.
- **Windows:** Scoop odmawia aktualizacji aplikacji, której procesy
  są aktywne, więc aktualizację stosuje odłączony proces pomocniczy
  podczas restartu aplikacji — pierwsze uruchomienie po aktualizacji
  może trwać nieco dłużej.

Ten sam popover oferuje również opcję **Odinstaluj**, zabezpieczoną
potwierdzeniem. Aplikacja kończy działanie, a odłączony proces
pomocniczy usuwa ją całkowicie: w systemach macOS/Linux najpierw zatrzymuje
usługę Homebrew, aby menedżer usług (launchd/systemd) nie mógł ponownie
uruchomić zamykanej aplikacji, a następnie deinstaluje formułę; w systemie Windows czeka
na zamknięcie aplikacji, kończy pozostałe procesy `android-mcp-proxy`
i uruchamia `scoop uninstall`. Obie ścieżki usuwają również katalog
danych aplikacji. Wpisy konfiguracyjne, które inne aplikacje
(klienci MCP) utworzyły dla `android-mcp-proxy`, pozostają
nietknięte, ponieważ należą do tych aplikacji.

## Trwały serwer UiAutomator2

Dla każdego podłączonego urządzenia backend utrzymuje trwały [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server) (v10.6.6) działający pod instrumentacją. Narzędzia `ui_*` (drzewo UI, akcje tap/swipe, screenshoty) są obsługiwane przez niego, gdy działa, a w przeciwnym razie transparentnie wracają do zwykłych poleceń `adb shell`.

- Oba APK serwera pobierane są jednorazowo z GitHub Releases do `~/.android-mcp-server/`, weryfikowane względem przypiętych skrótów SHA-256 (podobnie jak JAR serwera scrcpy) i instalowane tylko gdy ich brakuje lub są nieaktualne.
- Stan per urządzenie (`stopped / installing / starting / running / error / disabled`), wersja serwera i lokalny port forwardu są widoczne w panelu — w widgetach nagłówka **Połączone urządzenia** (obok widgetów ADB i scrcpy) oraz w szczegółach każdej sesji.
- Funkcję można przełączać w czasie działania (globalny przełącznik / restart per urządzenie w popoverze widgetu) albo wyłączyć przy starcie przez `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1`.

## Podgląd na żywo (scrcpy)

Panel może wyświetlać ekran urządzenia protokołem scrcpy v3.1: JAR serwera jest wysyłany per sesja i strumieniuje H.264 (do 768 px / 30 kl./s / 4 Mb/s) przez tunel ADB reverse, dekodowany we frontendzie przez WebCodecs (`@yume-chan/scrcpy-decoder-webcodecs`). Dotyk jest wstrzykiwany z powrotem przez socket kontrolny scrcpy. Stan strumieniowania per urządzenie pokazuje widget scrcpy w nagłówku **Połączone urządzenia**.

## Build

Wszystkie etapy builda i bramy jakości są połączone przez [Wireit](https://github.com/google/wireit) (inkrementalny orkiestrator builda Google) z buforowaniem opartym na hashu treści — ponowne uruchomienie `npm run build` pomija każdy krok, którego wejścia się nie zmieniły.

```
npm run verify             # PEŁNA weryfikacja (buforowana Wireit):
                            #   bramy jakości (build) + buildy release (rust, tauri)
npm run build              # tylko bramy jakości:
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # tylko zbuduj paczkę panelu administracyjnego (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (backend Rust)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (aplikacja Tauri)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### Bramy jakości, profilowania i analizy Rust

```
npm run setup:rust-tools   # wieloplatformowy bootstrap — instaluje wszystkie poniższe narzędzia
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, nightly toolchains dla dylint/miri)

# Bramy blokujące (uruchamiane przez `npm run build` via Wireit):
npm run cargo:fmt          # cargo fmt --check (formatowanie)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (advisories, bans, licenses, sources)
npm run cargo:machete      # cargo machete (nieużywane zależności)

# Bramy tylko nightly (osobny workflow CI rust-analysis.yml):
npm run cargo:dylint       # własne linty firmy (nightly-2026-10-15)
npm run cargo:miri         # detekcja bezpieczeństwa pamięci / UB (nightly)
npm run cargo:nightly      # oba: cargo:dylint + cargo:miri (buforowane Wireit)

# Benchmarki (na żądanie):
npm run bench              # benchmarki CPU criterion
npm run bench:callgrind    # benchmarki liczenia instrukcji gungraun (Callgrind)

# Profilowanie (na żądanie):
npm run profile:flamegraph # flamegraph CPU
npm run profile:samply     # profiler próbkujący CPU
npm run profile:dhat       # profilowanie sterty (feature dhat-heap)
```

## Testy

```
cargo test -p mcp-server    # testy jednostkowe Rust
npm run test:e2e            # build:rust (Wireit) + testy e2e Playwright
cargo run -p mcp-server --example uia2_live
                            # weryfikacja UiAutomator2 end-to-end na żywo na podłączonym
                            # urządzeniu/emulatorze (serial jako pierwszy argument)
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # weryfikacja parowania Wireless debugging na żywo na prawdziwym
                            # urządzeniu; dialog parowania z sześciocyfrowym kodem musi być otwarty
```

Zobacz [AGENTS.md](AGENTS.md) po szczegóły.

## Bezpieczeństwo (skan CVE Trivy)

Projekt używa [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) do uruchamiania skanera luk [Trivy](https://aquasecurity.github.io/trivy/) firmy Aqua Security. `trivy-scan` pobiera oficjalny plik binarny Trivy dla Twojego systemu operacyjnego/procesora przy pierwszym użyciu, weryfikuje jego sumę kontrolną SHA-256 i zapisuje go w katalogu pamięci podręcznej użytkownika. Nie jest wymagana ręczna instalacja.

```
npm run trivy:scan  # skan HIGH/CRITICAL (wyjście w formie tabeli); konfiguracja przez trivy.yaml
```

W CI (`.github/workflows/ci.yml`) zadanie `test` uruchamia pełny build Wireit, w tym `trivy:scan` jako bramę blokującą, plus `cargo fmt --check`, `cargo clippy`, `cargo deny check`, `cargo machete` oraz `cargo test`. Osobne zadanie `security-reports` generuje raporty JSON + HTML jako artefakty.

## Biblioteki i narzędzia

Projekt jest budowany na nowoczesnym, świadomym CPU łańcuchu narzędzi. Kluczowe biblioteki i narzędzia:

| Narzędzie | Wersja | Rola |
|-----------|--------|------|
| [Rust](https://www.rust-lang.org/) | stable | Backend (83 narzędzia MCP, host Tauri, proxy, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Tylko frontend UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler panelu administracyjnego |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Buforujący orkiestrator builda (łączy wszystkie kroki `npm run build` / `verify`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Skan CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Powłoka desktopowa panelu administracyjnego (zastępuje Electron) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | Audyt zależności / licencji / bezpieczeństwa (brama Wireit) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | Wykrywanie nieużywanych zależności (brama Wireit) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | Własne linty firmy (`tools/dylint/company_lints`, nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | Detekcja bezpieczeństwa pamięci / UB dla kodu `unsafe` (nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | Benchmarki CPU + detekcja regresji |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | Benchmarki liczenia instrukcji (deterministyczne, bez szumu) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | Profilowanie CPU (wizualizacja flamegraph) |
| [samply](https://github.com/mstange/samply) | 0.13.x | Profiler próbkujący CPU |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | Profilowanie sterty + analiza miejsc alokacji |


## Konfiguracja WiFi przy uruchomieniu

- Interaktywny kreator konfiguracji WiFi jest dostępny w panelu administracyjnym (Tauri app).
- Parowanie i połączenie są wykonywane przez kreator w interfejsie UI — nie są wymagane zmienne środowiskowe.

Zobacz [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) po szczegóły.

## Wybór urządzenia (`serial`)

Narzędzia wykonujące polecenia na urządzeniu obsługują opcjonalne pole `serial`.

### Zachowanie

- jeśli podasz `serial` → polecenie jest kierowane na określone urządzenie,
- jeśli pominiesz `serial` i jest dokładnie 1 `device` → serwer wybiera je automatycznie,
- jeśli pominiesz `serial` i jest więcej niż 1 `device` → serwer zwraca jasny błąd z listą numerów seryjnych i przykładem.

Przykładowy błąd:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

Uruchamia polecenie w kontekście UID aplikacji przez `run-as`.

### Parametry

- `packageName` (wymagany) — np. `com.example.myapp`
- `command` (wymagany) — polecenie shell wykonywane pod `run-as`
- `serial` (opcjonalny) — urządzenie docelowe

### Przykład użycia

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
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

Szczegółowa dokumentacja każdego narzędzia (parametry, przykłady) jest wbudowywana bezpośrednio w binarkę w czasie kompilacji (`include_dir!` / `include_str!` w `src-tauri/src/embedded.rs`). Pliki źródłowe znajdują się w `docs/tools/` i są dostępne w 12 językach:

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

Gdy zlokalizowana dokumentacja jest niedostępna, narzędzie automatycznie wraca do angielskiego.

## CI

`.github/workflows/ci.yml` uruchamia się przy push/PR do `main`
(z filtrowaniem ścieżek) i można go również wyzwolić ręcznie:
- **Zadanie `test`** — `ubuntu-latest`: `npm ci`, `npm run build`
  (bramy jakości Wireit), `cargo fmt --check`, `cargo clippy`,
  `cargo deny check`, `cargo machete` oraz jeden przebieg
  `cargo nextest` z instrumentacją, obsługujący zarówno bramę testów,
  jak i bramę 100% pokrycia linii; `macos-latest` dołącza do matrycy
  przy tagach wersji
- **Zadanie `test-windows`** — `windows-2025-vs2026`: te same bramy,
  pomijane, gdy diff nie może wpłynąć na Windows (brak zmian
  w `src-tauri/`, Cargo ani workflow)
- **Zadanie `security-reports`** — `ubuntu-latest`: blokująca brama
  CVE Trivy plus raporty JSON + HTML jako artefakty

Niepowodzenie dowolnego ciężkiego zadania anuluje cały przebieg,
więc zadania siostrzane zatrzymują się natychmiast zamiast marnować
minuty.
