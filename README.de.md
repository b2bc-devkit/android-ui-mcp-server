# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | **[Deutsch](README.de.md)** | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

Android MCP Server zur Automatisierung von Android-Geräten über ADB und UIAutomator2.

Er bietet **82 MCP-Tools** in drei Kategorien:

| Kategorie | Präfix | Anzahl | Beschreibung |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | Gerätekommunikation über ADB (shell, install, screenshot, logcat, Port-Weiterleitung, WiFi usw.) |
| UI | `ui_*` | 32 | UI-Automatisierung über UIAutomator2 (click, swipe, getTree, OCR, Bildabgleich, Zwischenablage usw.) |
| Playwright | `pw_*` | 28 | WebView-Automatisierung über das Chrome DevTools Protocol (click, eval, React-Baum, scroll usw.) |

## Architektur

**100% Rust-Backend.** Jedes Tool ist ein Struct, der das `McpTool`-Trait umsetzt (siehe `crates/mcp-server/src/tools/mcp_tool.rs`), nach der Konvention: **ein Struct = eine Datei**, Dateiname = Tool-Name (snake_case), z. B. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # Gemeinsames Trait
├── registry.rs           # Zentrale Registrierung aller Tools
├── adb/                  # 22 ADB-Tools
├── ui/                   # 32 UI-Tools
└── pw/                   # 28 Playwright/WebView-Tools
```

Das Server-Binary (`android-mcp-server`) startet sowohl den MCP-stdio-Transport (für KI-Agenten) als auch einen HTTP-Admin-UI-Server (axum + Socket.io) gleichzeitig.

### Admin-UI und i18n

Die Web-Schnittstelle (Admin-Panel) befindet sich in `ui/src/`. Es ist ein React-19-Frontend, das vom Rust-HTTP-Server ausgeliefert wird.

```
ui/src/
├── App.tsx               # Root-Komponente — verbindet Hooks und Komponenten
├── types.ts              # Gemeinsame Typen (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internationalisierung (12 Sprachen)
│   ├── index.ts          #   Bundle-Aggregator, t(), detectLocale()
│   ├── types.ts          #   Locale-, LocaleOption-Typen
│   └── ui/               #   UI-Strings (~160 Schlüssel × 12 Sprachen, en = Quelle der Wahrheit)
├── hooks/                # React-Hooks (jede State/Logik in separater Datei)
├── components/           # UI-Komponenten (eine Datei = eine Komponente)
└── utils/                # Reine Hilfsfunktionen (keine React-Abhängigkeit)
```

### Tauri-Desktop-App

Das Admin-Panel läuft in einer **Tauri**-Desktop-App (ersetzt die frühere Electron-App). Die Tauri-App startet den HTTP-Server in einer Hintergrund-Aufgabe und öffnet ein WebView-Fenster. KI-Clients starten das `android-mcp-server`-Binary direkt für den stdio-Transport.

## Build

```
npm run build         # vite build (UI) + biome:check (Lint) + trivy:scan (blockierende Gates)
npm run build:ui      # nur das Admin-UI-Bundle bauen
npm run build:rust    # cargo build --release -p mcp-server (Rust-Backend)
npm run build:tauri   # cargo build --release -p android-ui-mcp-server-app (Tauri-App)
npm run dev           # Server im Dev-Modus ausführen (cargo run -p mcp-server)
npm start             # gleich wie dev (cargo run -p mcp-server)
```

## Tests

```
cargo test -p mcp-server    # Rust-Unit-Tests
cargo test -p mcp-common    # Shared-Crate-Tests
cargo clippy -p mcp-server  # Lint (pedantic/nursery-Gates)
```

Siehe [AGENTS.md](AGENTS.md) für Details.

## Sicherheit (Trivy CVE-Scan)

Das Projekt verwendet [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan), um den Sicherheitslückenscanner [Trivy](https://aquasecurity.github.io/trivy/) von Aqua Security auszuführen. `trivy-scan` lädt die offizielle Trivy-Binärdatei für dein Betriebssystem/CPU beim ersten Einsatz herunter, prüft ihre SHA-256-Prüfsumme und cached sie im Benutzer-Cache-Verzeichnis. Keine manuelle Installation ist erforderlich.

```
npm run trivy:scan  # HIGH/CRITICAL-Scan (Tabellenausgabe); konfiguriert via trivy.yaml
```

In CI (`.github/workflows/ci.yml`) führt der Job `test` den vollständigen Wireit-Build inklusive `trivy:scan` als blockierendes Gate aus, plus `cargo check` und `cargo clippy`. Ein separater Job `security-reports` erzeugt JSON- + HTML-Berichte als Artefakte.

## Bibliotheken & Werkzeuge

Das Projekt basiert auf einer modernen Toolchain. Wichtige Bibliotheken und Werkzeuge:

| Werkzeug | Version | Rolle |
|----------|---------|-------|
| [Rust](https://www.rust-lang.org/) | stable | Backend-Server (82 MCP-Tools, HTTP, stdio, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Nur Frontend-UI (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler für das Admin-UI |
| [Biome](https://biomejs.dev/) | 2.x | Lint + Formatierung (ersetzt ESLint/Prettier, `all`-Regeln + Nursery) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Caching-Build-Orchestrator (verbindet `npm run build`-Schritte) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL-CVE-Scan (`@b2bc-devkit/trivy-scan`-Wrapper) |
| [Tauri](https://tauri.app/) | 2.x | Desktop-Shell für das Admin-Dashboard (ersetzt Electron) |

Build-Schritte (`vite`, `biome:check`, `trivy:scan`) sind über Wireit verbunden und werden als ein einziger `npm run build` mit Caching ausgeführt. Rust wird über `cargo check` und `cargo clippy` verifiziert.

## WiFi-Einrichtung beim Start

- Standardmäßig läuft der interaktive WiFi-Start-Wizard beim MCP-Start **immer** und öffnet die Web-UI in einem Browser.
- Sie können ihn explizit mit `ADB_WIFI_STARTUP_PROMPT=0` (oder `false` / `no` / `off`) deaktivieren.
- Wenn der Wizard deaktiviert ist (`ADB_WIFI_STARTUP_PROMPT=0`), kann der Server Umgebungsvariablen (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) verwenden, ohne die UI zu öffnen.

Siehe [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) für Details.

## Geräteauswahl (`serial`)

Tools, die Befehle auf einem Gerät ausführen, unterstützen ein optionales Feld `serial`.

### Verhalten

- wenn Sie `serial` angeben → richtet sich der Befehl an das angegebene Gerät,
- wenn Sie `serial` weglassen und es genau 1 `device` gibt → wählt der Server es automatisch aus,
- wenn Sie `serial` weglassen und es mehr als 1 `device` gibt → gibt der Server einen klaren Fehler mit einer Liste von Seriennummern und einem Beispiel zurück.

Beispielfehler:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

Führt einen Befehl im UID-Kontext der Anwendung über `run-as` aus.

### Parameter

- `packageName` (erforderlich) — z. B. `com.mparted`
- `command` (erforderlich) — Shell-Befehl, der unter `run-as` ausgeführt wird
- `serial` (optional) — Zielgerät

### Anwendungsbeispiel

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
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
- Die Wartezeit für den Queue-Slot kann über `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` geändert werden (Standard `20000`).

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

Detaillierte Dokumentation für jedes Tool (Parameter, Beispiele) befindet sich im Verzeichnis `docs/tools/`:

- `docs/tools/ar/` — Dokumentation auf Arabisch
- `docs/tools/de/` — Dokumentation auf Deutsch

## CI

`.github/workflows/ci.yml` wird bei Push/PR auf `main` ausgeführt, sowohl auf `ubuntu-latest` als auch `windows-latest`:
- `npm ci && npm run build && npm run test:coverage`
- Ein separater `security-scan`-Job führt den Trivy CVE-Scan aus (HIGH/CRITICAL, `--ignore-unfixed`)
