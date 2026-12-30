# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | **[Deutsch](README.de.md)** | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

Android MCP Server zur Automatisierung von Android-Geräten über ADB und UIAutomator2.

Er bietet **83 MCP-Tools** in vier Kategorien:

| Kategorie | Präfix | Anzahl | Beschreibung |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | Gerätekommunikation über ADB (shell, install, screenshot, logcat, Port-Weiterleitung, WiFi usw.) |
| UI | `ui_*` | 32 | UI-Automatisierung über UIAutomator2 (click, swipe, getTree, OCR, Bildabgleich, Zwischenablage usw.) |
| Playwright | `pw_*` | 28 | WebView-Automatisierung über das Chrome DevTools Protocol (click, eval, React-Baum, scroll usw.) |
| Diagnostics | `diag_*` | 1 | Selbstdiagnose des MCP-Servers (Lesen der internen Server-Logs — derselbe Stream wie im Diagnosebereich) |

## Architektur

**100% Rust-Backend.** Jedes Tool ist ein Struct, der das `McpTool`-Trait umsetzt (siehe `crates/mcp-server/src/tools/registry.rs`), nach der Konvention: **ein Struct = eine Datei**, Dateiname = Tool-Name (snake_case), z. B. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── registry.rs           # Zentrale Registrierung aller Tools
├── adb/                  # 22 ADB-Tools
├── ui/                   # 32 UI-Tools
└── pw/                   # 28 Playwright/WebView-Tools
```

Die Anwendung ist eine **native Tauri v2 Desktop-App** — ein einzelner Prozess, der den gesamten Backend-Zustand besitzt (MCP-Listener, ADB, Emulator-Cache, scrcpy, Diagnose, Tool-Registry). KI-Clients starten ein winziges `android-mcp-proxy`-Binary, das stdio ↔ authentifiziertes localhost TCP mit dem Tauri-Host verbindet. Das React-Frontend kommuniziert mit dem Backend ausschließlich über Tauris native IPC (`invoke` + `Channel<UiEvent>`) — kein HTTP-Server, kein Socket.IO, kein Browser-WebSocket.

### Admin-UI und i18n

Die Web-Schnittstelle (Admin-Panel) befindet sich in `ui/src/`. Es ist ein React-19-Frontend, das von Tauris WebView geladen wird und mit dem Rust-Backend über native IPC kommuniziert.

```
ui/src/
├── App.tsx               # Root-Komponente — verbindet Hooks und Komponenten
├── nativeClient.ts       # Single import point for @tauri-apps/api (invoke + Channel)
├── types.ts              # Gemeinsame Typen (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internationalisierung (12 Sprachen)
│   ├── index.ts          #   Bundle-Aggregator, t(), detectLocale()
│   ├── types.ts          #   Locale-, LocaleOption-Typen
│   └── ui/               #   UI-Strings (~430 Schlüssel × 12 Sprachen, en = Quelle der Wahrheit)
├── hooks/                # React-Hooks (jede State/Logik in separater Datei)
│   └── useUiEvents.ts      #   Subscribes to Channel<UiEvent> + gap detection → resync
├── components/           # UI-Komponenten (eine Datei = eine Komponente)
│   └── LivePreviewSection.tsx # Native Channel<Vec<u8>> live preview (no WebSocket)
└── utils/                # Reine Hilfsfunktionen (keine React-Abhängigkeit)
```

### Tauri-Desktop-App

Das Admin-Panel läuft in einer **Tauri v2**-Desktop-App. Die Tauri-App IST das Backend — sie startet den MCP-TCP-Listener, besitzt den gesamten gemeinsamen Zustand (`AppRuntime`) und liefert das React-Frontend über Tauris native WebView. KI-Clients starten `android-mcp-proxy` (eine winzige stdio ↔ TCP-Brücke), die sich mit dem MCP-Listener der Tauri-App über authentifiziertes localhost TCP verbindet. Siehe [ARCHITECTURE.md](ARCHITECTURE.md) für Details.

## Installation

### macOS (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # optional: Autostart bei der Anmeldung
```

Die Formel installiert die Tray-App `android-ui-mcp-server` und die
MCP-Brücke `android-mcp-proxy` als reine Universal-Binaries — es gibt
kein `.app`-Bundle. Die Distribution verzichtet bewusst auf Casks:
Homebrew überträgt die macOS-Quarantäneattribute auf per Cask
installierte ausführbare Dateien, wodurch unsignierte Binaries beim
direkten Starten hängen blieben (einschließlich `android-mcp-proxy`,
wenn es von KI-Clients gestartet wurde). Von der Formel installierte
Binaries unterliegen nicht der Quarantäne. Migration vom eingestellten
Cask? Führen Sie zuerst `brew uninstall --cask android-ui-mcp-server`
aus und installieren Sie dann die Formel wie oben.

**Lokale-Netzwerk-Berechtigung.** Drahtloses Debugging benötigt LAN-Zugriff, und macOS ordnet jede Verbindung — auch die des von der App gestarteten ADB-Servers — der Identität der App zu. Die Binärdatei trägt ihre Bundle-Identität eingebettet im ausführbaren Programm, daher kann macOS beim ersten Netzwerkzugriff den Dialog „möchte auf Geräte in Ihrem lokalen Netzwerk zugreifen“ anzeigen. Bestätigen Sie ihn einmal; die Berechtigung ist an die Bundle-ID gekoppelt und überlebt Paketmanager-Upgrades. Wurde der Dialog abgelehnt oder geschlossen, schlagen Kopplung und Verbindung still mit „No route to host“ fehl — aktivieren Sie die App erneut in Systemeinstellungen → Datenschutz & Sicherheit → Lokale Netzwerke.

### Windows (Scoop)

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

Das Paket installiert `android-ui-mcp-server.exe` und
`android-mcp-proxy.exe` nebeneinander und erstellt eine
Startmenü-Verknüpfung für die Tray-App. Es erfordert die WebView2
Runtime, die unter Windows 11 und auf den meisten aktuellen
Windows-10-Systemen vorinstalliert ist.
Die erste MCP-Clientverbindung startet die Tray-App automatisch, falls sie noch nicht läuft; die Startmenü-Verknüpfung wird nur benötigt, um das Dashboard manuell zu öffnen.
Das Paket ist auf [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false) indexiert.

### Linux (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # optional: Autostart bei der Anmeldung
```

Dieselbe Homebrew-Formel bedient macOS und Linux. Die Binärdateien binden
die systemeigenen GTK/WebKit-Bibliotheken, daher installieren Sie diese zuerst
mit dem Paketmanager Ihrer Distribution — Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, Fedora:
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`. Unter Linux
registriert `brew services` eine systemd-Benutzereinheit.

## Updates und Deinstallation

Die App hält sich über den Paketmanager, mit dem sie installiert
wurde, selbst auf dem neuesten Stand. Die obere Leiste zeigt die
installierte Version als kleinen Chip; beim Überfahren mit der Maus
werden die Update-Details eingeblendet. Wenn ein neues Release
veröffentlicht wird, lädt die App es im Hintergrund herunter und
bereitet es vor, und der Chip wird zur Schaltfläche
**Neu starten, um zu aktualisieren**.

- **macOS/Linux:** die Prüfung aktualisiert das Homebrew-Tap und führt
  `brew upgrade` aus, während die App weiterläuft — der Neustart in die neue
  Version erfolgt also sofort.
- **Windows:** Scoop verweigert das Upgrade einer Anwendung, deren
  Prozesse noch laufen, daher wird das Upgrade von einem losgelösten
  Hilfsprozess angewendet, während die App neu startet — der erste
  Start nach einem Update kann etwas länger dauern.

Dasselbe Popover bietet auch **Deinstallieren** an, abgesichert durch
eine Bestätigung. Die App beendet sich und ein losgelöster
Hilfsprozess entfernt sie vollständig: Unter macOS stoppt er zuerst
den Homebrew-Service, damit der Dienstmanager (launchd/systemd) die sich beendende App nicht neu
starten kann, und deinstalliert dann die Formel; unter Windows wartet
er auf das Beenden der App, beendet übrig gebliebene
`android-mcp-proxy`-Prozesse und führt `scoop uninstall` aus. Beide
Pfade entfernen auch das Anwendungsdatenverzeichnis.
Konfigurationseinträge, die andere Anwendungen (MCP-Clients) für
`android-mcp-proxy` erstellt haben, bleiben unberührt, weil sie diesen
Anwendungen gehören.

## Persistenter UiAutomator2-Server

Für jedes verbundene Gerät hält das Backend einen persistenten [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server) (v10.6.6) unter Instrumentation am Laufen. `ui_*`-Tools (UI-Baum, Tap/Swipe-Aktionen, Screenshots) werden von ihm bedient, solange er läuft, und fallen ansonsten transparent auf einfache `adb shell`-Befehle zurück.

- Beide Server-APKs werden einmalig von GitHub Releases nach `~/.android-mcp-server/` heruntergeladen, gegen fixierte SHA-256-Prüfsummen verifiziert (wie auch das scrcpy-Server-JAR) und nur installiert, wenn sie fehlen oder veraltet sind.
- Der Zustand pro Gerät (`stopped / installing / starting / running / error / disabled`), die Serverversion und der lokale Forward-Port werden in der Admin-UI angezeigt — in den Widgets der **Verbundene Geräte**-Kopfzeile (neben den ADB- und scrcpy-Widgets) und in den Details jeder Sitzung.
- Das Feature lässt sich zur Laufzeit umschalten (globaler Schalter / Restart pro Gerät im Widget-Popover) oder beim Start über `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1` deaktivieren.

## Live-Vorschau (scrcpy)

Die Admin-UI kann einen Gerätebildschirm mit dem scrcpy-v3.1-Protokoll spiegeln: Das Server-JAR wird pro Sitzung gepusht und streamt H.264 (bis zu 768 px / 30 fps / 4 Mbit/s) über einen ADB-Reverse-Tunnel, im Frontend mit WebCodecs (`@yume-chan/scrcpy-decoder-webcodecs`) dekodiert. Touch-Eingaben werden über den scrcpy-Control-Socket zurückinjiziert. Der Streaming-Zustand pro Gerät wird im scrcpy-Widget der **Verbundene Geräte**-Kopfzeile angezeigt.

## Build

Alle Build- und Quality-Gates sind über [Wireit](https://github.com/google/wireit) (Googles inkrementeller Build-Orchestrator) mit Content-Hash-Caching verbunden — ein erneuter `npm run build` überspringt jeden Schritt, dessen Eingaben sich nicht geändert haben.

```
npm run verify             # VOLLSTÄNDIGE Verifikation (Wireit-gecacht):
                            #   Quality-Gates (build) + Release-Builds (rust, tauri)
npm run build              # nur Quality-Gates:
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # nur das Admin-UI-Bundle bauen (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (Rust-Backend)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (Tauri-App)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### Rust-Qualitäts-, Profilierungs- und Analyse-Gates

```
npm run setup:rust-tools   # plattformübergreifendes Bootstrap — installiert alle unten genannten Tools
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, Nightly-Toolchains für dylint/miri)

# Blockierende Gates (durch `npm run build` via Wireit ausgeführt):
npm run cargo:fmt          # cargo fmt --check (Formatierung)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (Advisories, Bans, Lizenzen, Quellen)
npm run cargo:machete      # cargo machete (unggenutzte Abhängigkeiten)

# Nur-Nightly-Gates (separater rust-analysis.yml CI-Workflow):
npm run cargo:dylint       # unternehmensspezifische Custom-Lints (nightly-2026-10-15)
npm run cargo:miri         # Speichersicherheits-/UB-Erkennung (nightly)
npm run cargo:nightly      # beide: cargo:dylint + cargo:miri (Wireit-gecacht)

# Benchmarks (auf Abruf):
npm run bench              # criterion CPU-Benchmarks
npm run bench:callgrind    # gungraun (Callgrind) Befehlszählungs-Benchmarks

# Profiling (auf Abruf):
npm run profile:flamegraph # CPU-Flamegraph
npm run profile:samply     # CPU-Sampling-Profiler
npm run profile:dhat       # Heap-Profiling (Feature dhat-heap)
```

## Tests

```
cargo test -p mcp-server    # Rust-Unit-Tests
npm run test:e2e            # build:rust (Wireit) + Playwright-e2e-Tests
cargo run -p mcp-server --example uia2_live
                            # Live-End-to-End-Verifikation von UiAutomator2 auf einem
                            # verbundenen Gerät/Emulator (Serial als erstes Argument)
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # Live-Verifikation des Wireless-Debugging-Pairings auf einem echten
                            # Gerät; der Pairing-Dialog mit dem sechsstelligen Code muss geöffnet sein
```

Siehe [AGENTS.md](AGENTS.md) für Details.

## Sicherheit (Trivy CVE-Scan)

Das Projekt verwendet [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan), um den Sicherheitslückenscanner [Trivy](https://aquasecurity.github.io/trivy/) von Aqua Security auszuführen. `trivy-scan` lädt die offizielle Trivy-Binärdatei für dein Betriebssystem/CPU beim ersten Einsatz herunter, prüft ihre SHA-256-Prüfsumme und cached sie im Benutzer-Cache-Verzeichnis. Keine manuelle Installation ist erforderlich.

```
npm run trivy:scan  # HIGH/CRITICAL-Scan (Tabellenausgabe); konfiguriert via trivy.yaml
```

In CI (`.github/workflows/ci.yml`) führt der Job `test` den vollständigen Wireit-Build inklusive `trivy:scan` als blockierendes Gate aus, plus `cargo fmt --check`, `cargo clippy`, `cargo deny check`, `cargo machete` und `cargo test`. Ein separater Job `security-reports` erzeugt JSON- + HTML-Berichte als Artefakte.

## Bibliotheken & Werkzeuge

Das Projekt basiert auf einer modernen, CPU-bewussten Toolchain. Wichtige Bibliotheken und Werkzeuge:

| Werkzeug | Version | Rolle |
|----------|---------|-------|
| [Rust](https://www.rust-lang.org/) | stable | Backend (83 MCP-Tools, Tauri-Host, Proxy, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Nur Frontend-UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler für das Admin-UI |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Caching-Build-Orchestrator (verbindet alle `npm run build` / `verify`-Schritte) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL-CVE-Scan (`@b2bc-devkit/trivy-scan`-Wrapper) |
| [Tauri](https://tauri.app/) | 2.x | Desktop-Shell für das Admin-Dashboard (ersetzt Electron) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | Abhängigkeits-/Lizenz-/Security-Audit (Wireit-Gate) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | Erkennung ungenutzter Abhängigkeiten (Wireit-Gate) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | Unternehmensspezifische Custom-Lints (`tools/dylint/company_lints`, Nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | Speichersicherheits-/UB-Erkennung für `unsafe`-Code (Nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | CPU-Benchmarks + Regressionserkennung |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | Befehlszählungs-Benchmarks (deterministisch, kein Rauschen) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | CPU-Profiling (Flamegraph-Visualisierung) |
| [samply](https://github.com/mstange/samply) | 0.13.x | CPU-Sampling-Profiler |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | Heap-Profiling + Analyse von Allokationsstellen |


## WiFi-Einrichtung beim Start

- Der interaktive WiFi-Einrichtungs-Wizard ist im Admin-Dashboard verfügbar (Tauri app).
- Pairing und Verbindung werden über den Wizard durchgeführt — keine Umgebungsvariablen erforderlich.

Siehe [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) für Details.

## Geräteauswahl (`serial`)

Tools, die Befehle auf einem Gerät ausführen, unterstützen ein optionales Feld `serial`.

### Verhalten

- wenn Sie `serial` angeben → richtet sich der Befehl an das angegebene Gerät,
- wenn Sie `serial` weglassen und es genau 1 `device` gibt → wählt der Server es automatisch aus,
- wenn Sie `serial` weglassen und es mehr als 1 `device` gibt → gibt der Server einen klaren Fehler mit einer Liste von Seriennummern und einem Beispiel zurück.

Beispielfehler:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

Führt einen Befehl im UID-Kontext der Anwendung über `run-as` aus.

### Parameter

- `packageName` (erforderlich) — z. B. `com.example.myapp`
- `command` (erforderlich) — Shell-Befehl, der unter `run-as` ausgeführt wird
- `serial` (optional) — Zielgerät

### Anwendungsbeispiel

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
}
```

### `run-as`-Voraussetzungen

- die App muss installiert sein,
- die App muss `run-as` unterstützen (debuggable),
- der Befehl wird über `sh -c` ausgeführt (unterstützt Weiterleitungen, `;`, `|` usw.).

## WebView- und Playwright/React-Tools (`pw_*`)

Die Playwright/React-Tools für WebView arbeiten auf einer aktiven CDP-Verbindung.

### Verbindungsbehandlung

- wenn es keine aktive Verbindung gibt und genau **1** WebView erkannt wird → wird die Verbindung automatisch hergestellt,
- wenn **mehr als 1** WebView erkannt wird → müssen Sie `packageName` angeben (funktioniert in allen `pw_*`-Tools, z. B. `pw_getReactTree`, `pw_click`) oder manuell `ui_webview` mit dem Befehl `connect` verwenden,
- wenn kein WebView erkannt wird → stellen Sie sicher, dass der WebView-Bildschirm sichtbar ist und `webContentsDebuggingEnabled=true`.

### Parallele `pw_*`-Aufrufe

- `pw_*`-Anfragen werden pro Controller-Sitzung serialisiert, um RPC-Rennen bei parallelen Aufrufen zu vermeiden (z. B. `pw_eval` + `pw_getReactTree`).

### Smoke-Szenario (WebView + `pw_*`)

Die folgende Abfolge ermöglicht es Ihnen, schnell zu überprüfen, ob der CDP-Kanal und die `pw_*`-Tools korrekt funktionieren.

1) Verfügbare WebViews auflisten

```json
{
	"command": "list"
}
```

2) (Optional) explizites Verbinden, wenn mehrere WebViews vorhanden sind

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) Einfacher JS-Test im WebView

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) React-Baum-Test

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Hinweis: `pw_getReactTree` verfügt nun über einen schnellen Preflight. Wenn der aktuelle WebView keinen React-Hook hat (`__REACT_DEVTOOLS_GLOBAL_HOOK__`), gibt das Tool sofort eine leere Struktur und eine `warning` zurück, anstatt auf den vollständigen RPC-Timeout zu warten.

Erwartetes Ergebnis:
- kein `Not connected to any WebView`-Fehler,
- eine korrekte Antwort für `pw_eval`,
- ein zurückgegebener Baum (oder eine kontrollierte Meldung, wenn der Bildschirm keine React-App ist).

Bei einem fehlgeschlagenen `connect` enthält die Antwort nun:
- `error` mit dem spezifischen Grund (`Reason: ...`),
- `details` (einschließlich `packageName`, `socketName`, einem Diagnose-Hinweis).

## Tool-Dokumentation

Detaillierte Dokumentation für jedes Tool (Parameter, Beispiele) wird zur Kompilierzeit direkt in das Binary eingebettet (`include_dir!` / `include_str!` in `src-tauri/src/embedded.rs`). Die Quelldateien befinden sich in `docs/tools/` und sind in 12 Sprachen verfügbar:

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

Wenn eine lokalisierte Dokumentation nicht verfügbar ist, fällt das Tool automatisch auf Englisch zurück.

## CI

`.github/workflows/ci.yml` wird bei Push/PR auf `main` ausgeführt
(mit Pfadfilterung) und kann auch manuell ausgelöst werden:
- **`test`-Job** — `ubuntu-latest`: `npm ci`, `npm run build`
  (Wireit-Quality-Gates), `cargo fmt --check`, `cargo clippy`,
  `cargo deny check`, `cargo machete` und ein instrumentierter
  `cargo nextest`-Run, der sowohl das Test-Gate als auch das Gate
  für 100 % Zeilenabdeckung abdeckt; `macos-latest` kommt bei
  Versions-Tags zur Matrix hinzu
- **`test-windows`-Job** — `windows-2025-vs2026`: gleiche Gates,
  wird übersprungen, wenn der Diff Windows nicht betreffen kann
  (keine `src-tauri/`-, Cargo- oder Workflow-Änderungen)
- **`security-reports`-Job** — `ubuntu-latest`: blockierendes
  Trivy-CVE-Gate plus JSON- + HTML-Berichte als Artefakte

Schlägt einer der aufwendigen Jobs fehl, wird der gesamte Run
abgebrochen, sodass die Schwester-Jobs sofort stoppen, statt
Minuten zu verschwenden.
