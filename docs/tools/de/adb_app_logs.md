# adb_app_logs

Umfassende, kategorisierte Protokolle aus einer Android-Anwendung abrufen.

## Beschreibung

Ruft Protokolle aus mehreren Quellen ab und ordnet sie in Kategorien ein: Java/Kotlin-Anwendungsprotokolle, WebView/React Native/Capacitor JavaScript-Konsolenprotokolle, native C/C++ NDK-Protokolle, Systemprotokolle (ActivityManager, PackageManager) und Absturzprotokolle (FATAL EXCEPTIONS, ANR, native Abstürze).

Unterstützt inkrementelles Abfragen (`incrementalMode`), sodass Sie nur Protokolle seit dem letzten Aufruf erhalten — nützlich für die kontinuierliche Überwachung ohne doppelte Einträge.

Die Protokollfilterung verwendet `adb logcat` mit PID-basierter Filterung, die aus dem Paketnamen abgeleitet wird, sodass nur Protokolle der Ziel-App zurückgegeben werden.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Paketname der Anwendung, z. B. `com.example.myapp` |
| lines | number | | 200 | Maximale Protokollzeilen pro Kategorie |
| logLevel | string | | `DEBUG` | Mindeststufe: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Java/Kotlin-Anwendungsprotokolle einbeziehen |
| includeWebViewLogs | boolean | | true | WebView/React Native JS-Konsolenprotokolle einbeziehen |
| includeNativeLogs | boolean | | true | Native C/C++ NDK-Protokolle einbeziehen |
| includeSystemLogs | boolean | | true | Systemprotokolle in Bezug auf die App einbeziehen |
| includeCrashLogs | boolean | | true | Absturzprotokolle und Stack-Traces einbeziehen |
| since | string | | — | Nur Protokolle seit diesem Zeitstempel zurückgeben (z. B. `"MM-DD HH:MM:SS.mmm"` oder relativ wie `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Nur Protokolle seit dem letzten Aufruf dieses Tools für dieses Paket zurückgeben |
| clearBuffer | boolean | | false | Logcat-Puffer vor dem Lesen leeren |
| serial | string | | — | Seriennummer des Zielgeräts, wenn mehrere Geräte verbunden sind |

## Hinweise

- WebView-Protokolle können doppelte Einträge enthalten, wenn sowohl `includeWebViewLogs` als auch `includeAppLogs` aktiviert sind.
- `incrementalMode` verfolgt den letzten Abfrage-Zeitstempel pro Paket im Speicher für die Lebensdauer der MCP-Server-Sitzung.
- Verwenden Sie `since` für einmalige historische Abfragen; verwenden Sie `incrementalMode` für wiederholte Abfrage-Schleifen.

## Beispiele

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
