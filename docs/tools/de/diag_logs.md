# diag_logs

Liest die internen Diagnoseprotokolle des MCP-Servers — denselben Stream, der im Diagnosebereich der Admin-UI angezeigt wird.

## Beschreibung

Gibt die letzten Zeilen aus dem internen Ringpuffer des Servers zurück (maximal 1000 Zeilen werden vorgehalten). Dies ist die eigene Laufzeit-Ausgabe des Servers: WLAN-Pairing und mDNS-Erkennung, Zustand und Neustarts des adb-Servers, Lebenszyklus von scrcpy-Live-Vorschau und UIAutomator2, Emulator-Tracking, MCP-Client-Verbindungen und Tool-Aufruf-Tracing.

Verwenden Sie dieses Tool, um den Server selbst zu diagnostizieren — warum ein Pairing fehlgeschlagen ist, ob ein Gerät erkannt wurde, was während eines Tool-Aufrufs geschah. Für Logs **vom Android-Gerät** verwenden Sie stattdessen `adb_logcat` oder `adb_app_logs`.

Jede Zeile ist selbstbeschreibend in der Form `[<rfc3339-Zeitstempel>] [<LEVEL>] <Nachricht>`, wobei der Nachrichtentext meist mit einem geklammerten Komponenten-Tag wie `[ADB]`, `[DAEMON]`, `[SCRCPY]`, `[UIA2]`, `[EMULATOR]`, `[NET]` oder `[MCP]` beginnt. Einige Statuszeilen (Wizard-Fortschritt, Terminal-Echos) haben kein Zeitstempel-/Level-Präfix und werden als Level `info` mit der Komponente `other` behandelt.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| component | string |  | Filter auf das kanonische Komponenten-Tag (Kleinbuchstaben, z. B. `adb`, `daemon`, `scrcpy`, `uia2`, `emulator`, `net`, `diagnostics`; `other` für Zeilen ohne Tag) |
| count | number |  | Anzahl der neuesten passenden Zeilen (max. 1000) |
| level | string |  | Mindestschweregrad: `trace`, `debug`, `info`, `warn` oder `error`. `warn` liefert Warnungen und Fehler; `error` nur Fehler |
| search | string |  | Teilstringfilter ohne Groß-/Kleinschreibung auf die rohe Zeile (z. B. eine Geräteseriennummer, ein IP-Endpunkt, `track-devices`) |
<!-- TOOL_PARAMETERS_END -->

## Ergebnisfelder

| Feld | Beschreibung |
|-------|-------------|
| lines | Die passenden Logzeilen, älteste zuerst |
| count | Anzahl der zurückgegebenen Zeilen |
| matched | Gesamtzahl der zum Filter passenden Zeilen vor der Kürzung auf `count` |
| bufferLines | Gesamtzahl der aktuell im Serverpuffer vorgehaltenen Zeilen |
| components | Sortierte Liste der im Puffer vorhandenen Komponenten-Tags — Hilfe zur Entdeckung von Werten für den `component`-Filter |

## Beispiele

```json
{ "count": 200, "level": "warn" }
```

```json
{ "component": "adb", "level": "error", "count": 50 }
```

```json
{ "search": "emulator-5554", "count": 100 }
```
