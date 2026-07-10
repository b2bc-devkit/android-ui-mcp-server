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

Jedes Tool ist als Klasse implementiert, die das `McpTool`-Interface umsetzt (siehe `src/tools/McpTool.ts`), nach einer Java-ähnlichen Konvention: **eine Klasse = eine Datei**, Dateiname = Klassenname (PascalCase), z. B. `DevicesTool.ts` → `adb_devices`.

```
src/tools/
├── McpTool.ts            # Gemeinsames Interface
├── registry.ts           # Zentrale Registrierung aller Tools
├── invocationContext.ts  # AsyncLocalStorage-Kontext für Logging
├── toolProgress.ts       # Fortschrittsbericht
├── adb/                  # 22 ADB-Tools
├── ui/                   # 32 UI-Tools
└── pw/                   # 28 Playwright/WebView-Tools
```

### Admin-UI und i18n

Die Web-Schnittstelle (Admin-Panel) befindet sich in `ui/src/`. Sie wurde auf einer
modularen React-19-Architektur neu aufgebaut — jede Komponente, jeder Hook und jedes
Utility ist eine separate Datei mit JSDoc.

```
ui/src/
├── App.tsx               # Root-Komponente — verbindet Hooks und Komponenten (~600 Zeilen)
├── types.ts              # Gemeinsame Typen (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internationalisierung (12 Sprachen)
│   ├── index.ts          #   Bundle-Aggregator, t(), detectLocale()
│   ├── types.ts          #   Locale-, LocaleOption-Typen
│   └── ui/               #   UI-Strings (~160 Schlüssel × 12 Sprachen, en = Quelle der Wahrheit)
├── hooks/                # React-Hooks (jede State/Logik in separater Datei)
│   ├── useSocket.ts      #   Socket.io-Verbindung + diagnostic-snapshot/log-Ereignisse
│   ├── useBootstrap.ts   #   Initialer /bootstrap-Abruf (TanStack Query)
│   ├── useWizard.ts      #   Wizard-Status + API-Handler (transport, pairing, connect)
│   ├── useSessions.ts    #   Sitzungsverwaltung (disconnect, reconnect, quick-reconnect)
│   ├── useConsole.ts     #   Auto-Scroll der Konsole + SimpleBar-Ref
│   ├── useConnectLookup.ts # Connect-lookup Info-Alert Einblend-Animation
│   └── useTools.ts       #   Tool-Erweiterung + MD-Dokumentabruf
├── components/           # UI-Komponenten (eine Datei = eine Komponente)
│   ├── Header.tsx        #   Kopfzeile (Logo, ADB, Sprache, Theme, Pin)
│   ├── InfoSection.tsx   #   Status-/Info-Banner
│   ├── SessionsList.tsx  #   Aktive Sitzungen + Schnell-Wiederverbindung
│   ├── Wizard.tsx        #   4-stufiger Pairing-Wizard (USB/WiFi/QR/Manual/Connect)
│   ├── AgentsList.tsx    #   KI-Agenten mit Badges
│   ├── ToolProgress.tsx  #   Aufrufverlauf mit Fortschrittsbalken
│   ├── ToolsList.tsx     #   Tool-Liste mit MD-Dokumenten und Verlauf
│   └── Diagnostics.tsx   #   Diagnose-Panel (Konsole, Phase, Socket, Logs)
└── utils/                # Reine Hilfsfunktionen (keine React-Abhängigkeit)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

Das englische Bundle (`i18n/ui/en.ts`) ist die Quelle der Wahrheit für UI-Schlüssel — andere
Sprachen erben fehlende Schlüssel zur Laufzeit von `en`. Schlüssel sind typsicher
(`UiStrings = typeof en`), sodass ein Tippfehler in einem Schlüssel zur Kompilierzeit von `tsc` erkannt wird.

### Electron

Das Admin-Panel läuft in einer dedizierten **Electron**-App (v43) anstelle des
Standardbrowsers des Systems. Der MCP-Server ist der Hauptprozess — nach dem Start
und der Auswahl eines HTTP-Ports erzeugt er den Electron-Prozess als abgetrennten
Kind-Prozess (`stdio: 'ignore'`), der den Port aus einer temporären Datei liest und
`http://127.0.0.1:{port}/` lädt. Dadurch bleibt die stdio-Verbindung des Servers mit dem KI-
Agenten (MCP-Protokoll) erhalten, während Electron unabhängig als UI-Fenster läuft.

Wenn Electron nicht verfügbar ist (z. B. CI, Headless-Umgebungen), öffnet der Server
automatisch den Standardbrowser als Fallback.

```
electron/
└── launcher.cjs        # Electron-Hauptprozess — einziger Einstiegspunkt, startet Server + öffnet Dashboard
```

## Build

```
npm run build         # vite build (UI) + tsc (Server) + knip + trivy:scan (blockierende Gates)
npm run build:ui      # nur das Admin-UI-Bundle bauen
npm run build:full    # build (gleich wie build, aus Abwärtskompatibilität erhalten)
npm run knip          # eigenständiger Dead-Code-Scan (knip)
npm run dev           # Server im Dev-Modus ausführen (tsx, startet Electron automatisch)
npm start             # kompilierten Server ausführen (node dist/index.js, startet Electron automatisch)
npm run electron      # Electron eigenständig ausführen (verbindet sich mit einem bereits laufenden Server)
```

## Tests

```
npm test             # vollständige Suite (vitest run); e2e übersprungen ohne MCP_TEST_SERIAL
npm run test:watch   # Watch-Modus
npm run test:coverage
npm run test:emulator  # einen AVD-Emulator starten und die vollständigen Tests ausführen (e2e + Test-Agent)
npm run test:device    # ein echtes Gerät auswählen und die vollständigen Tests ausführen
```

Siehe [AGENTS.md](AGENTS.md) für Details.

## Sicherheit (Trivy CVE-Scan)

Das Projekt verwendet [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan), um den Sicherheitslückenscanner [Trivy](https://aquasecurity.github.io/trivy/) von Aqua Security auszuführen. `trivy-scan` lädt die offizielle Trivy-Binärdatei für dein Betriebssystem/CPU beim ersten Einsatz herunter, prüft ihre SHA-256-Prüfsumme und cached sie im Benutzer-Cache-Verzeichnis. Keine manuelle Installation ist erforderlich.

Es gibt eine einzelne Aufgabe `npm run trivy:scan`, die über `trivy.yaml` konfiguriert wird.

```
npm run trivy:scan  # HIGH/CRITICAL-Scan (Tabellenausgabe); konfiguriert via trivy.yaml
```

In CI (`.github/workflows/ci.yml`) führt der Job `test` den vollständigen Wireit-Build inklusive `trivy:scan` als blockierendes Gate aus, und ein separater Job `security-reports` erzeugt JSON- + HTML-Berichte als Artefakte.

## Dead-Code-Analyse (Knip)

Das Projekt verwendet [Knip](https://knip.dev/), um ungenutzte Dateien, Exporte, Abhängigkeiten und Typen zu erkennen.
Knip ist ein **blockierender Schritt** in `npm run build` (nach `tsc`), sodass jeglicher Dead-Code den Build
sowohl lokal als auch in CI fehlschlagen lässt.

```
npm run knip              # eigenständiger Scan (Exit-Code 1 bei gefundenen Problemen)
npx knip --no-exit-code   # Bericht ohne Exit-Code
```

Die Konfiguration befindet sich in `knip.json`. Einstiegspunkte: `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(knip erkennt `src/index.ts` und `ui/src/main.tsx` automatisch aus `package.json`/`tsconfig.json`).

## Bibliotheken & Werkzeuge

Das Projekt basiert auf einer modernen, CPU-bewussten Toolchain. Wichtige Bibliotheken und Werkzeuge:

| Werkzeug | Version | Rolle |
|----------|---------|-------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Typsicherer Server + UI (Strict-Modus) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler für das Admin-UI (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | Test-Runner (Unit + Contract + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + Formatierung (ersetzt ESLint/Prettier, `all`-Regeln + Nursery) |
| [Knip](https://knip.dev/) | 6.x | Dead-Code-Analyse (blockierender Build-Schritt) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Caching-Build-Orchestrator (verbindet `npm run build`-Schritte) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL-CVE-Scan (`@b2bc-devkit/trivy-scan`-Wrapper) |
| [Electron](https://www.electronjs.org/) | 43.x | Desktop-Shell für das Admin-Dashboard |

Alle Build-Schritte (`tsc`, `vite`, `knip`, `biome:check`, `trivy:scan`) sind
über Wireit verbunden und werden als ein einziger `npm run build` mit Caching und paralleler Ausführung gestartet.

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
