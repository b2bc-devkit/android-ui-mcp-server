# adb_app_logs

Umfassende, kategorisierte Logs einer Android-Anwendung abrufen.

## Beschreibung

Ruft Logs aus mehreren Quellen ab und kategorisiert sie: Java/Kotlin-Anwendungslogs, WebView/React Native/Capacitor JavaScript-Konsolenlogs, native C/C++ NDK-Logs, Systemlogs (ActivityManager, PackageManager) und Absturzlogs (FATAL EXCEPTIONS, ANR, native Abstürze).

Unterstützt inkrementelles Polling (`incrementalMode`), sodass nur Logs seit dem letzten Aufruf zurückgegeben werden – nützlich für kontinuierliche Überwachung ohne Duplikate.

Die Log-Filterung nutzt `adb logcat` mit PID-basierter Filterung, abgeleitet aus dem Paketnamen, um sicherzustellen, dass nur Logs der Zielanwendung zurückgegeben werden.

## Parameter

| Parameter | Typ | Erforderlich | Standard | Beschreibung |
|-----------|-----|-------------|----------|-------------- |
| packageName | string | ✓ | — | Paketname der Anwendung, z. B. `com.example.myapp` |
| lines | number | | 200 | Max. Logzeilen pro Kategorie |
| logLevel | string | | `DEBUG` | Mindestlevel: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Java/Kotlin-Anwendungslogs einschließen |
| includeWebViewLogs | boolean | | true | WebView/React Native JS-Konsolenlogs einschließen |
| includeNativeLogs | boolean | | true | Native C/C++ NDK-Logs einschließen |
| includeSystemLogs | boolean | | true | Systemlogs der App einschließen |
| includeCrashLogs | boolean | | true | Absturzlogs und Stack Traces einschließen |
| since | string | | — | Nur Logs seit diesem Zeitstempel zurückgeben (z. B. `"MM-DD HH:MM:SS.mmm"` oder relativ wie `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Nur Logs seit dem letzten Toolaufruf für dieses Paket zurückgeben |
| clearBuffer | boolean | | false | Logcat-Puffer vor dem Lesen leeren |
| serial | string | | — | Geräteseriennummer bei mehreren verbundenen Geräten |

## Hinweise

- WebView-Logs können Duplikate enthalten, wenn sowohl `includeWebViewLogs` als auch `includeAppLogs` aktiviert sind.
- `incrementalMode` speichert den letzten Abfragezeitpunkt pro Paket im Speicher der MCP-Serversitzung.
- `since` für einmalige historische Abfragen verwenden; `incrementalMode` für wiederholte Polling-Schleifen.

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
