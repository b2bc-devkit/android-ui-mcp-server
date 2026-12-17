# adb_app_logs

Umfassende, kategorisierte Protokolle aus einer Android-Anwendung abrufen.

## Beschreibung

Ruft Protokolle aus mehreren Quellen ab und ordnet sie in Kategorien ein: Java/Kotlin-Anwendungsprotokolle, WebView/React Native/Capacitor JavaScript-Konsolenprotokolle, native C/C++ NDK-Protokolle, Systemprotokolle (ActivityManager, PackageManager) und Absturzprotokolle (FATAL EXCEPTIONS, ANR, native Abstürze).

Unterstützt inkrementelles Abfragen (`incrementalMode`), sodass Sie nur Protokolle seit dem letzten Aufruf erhalten — nützlich für die kontinuierliche Überwachung ohne doppelte Einträge.

Die Protokollfilterung verwendet `adb logcat` mit PID-basierter Filterung, die aus dem Paketnamen abgeleitet wird, sodass nur Protokolle der Ziel-App zurückgegeben werden.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| count | number |  | Maximale Protokollzeilen pro Kategorie |
| package | string | ✓ | Paketname der Anwendung, z. B. `com.example.myapp` |
| serial | string |  | Seriennummer des Zielgeräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- WebView-Protokolle können doppelte Einträge enthalten, wenn sowohl `includeWebViewLogs` als auch `includeAppLogs` aktiviert sind.
- `incrementalMode` verfolgt den letzten Abfrage-Zeitstempel pro Paket im Speicher für die Lebensdauer der MCP-Server-Sitzung.
- Verwenden Sie `since` für einmalige historische Abfragen; verwenden Sie `incrementalMode` für wiederholte Abfrage-Schleifen.

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
