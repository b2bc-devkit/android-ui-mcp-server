# adb_app_logs

Pobierz kompleksowe, skategoryzowane logi z aplikacji Android.

## Opis

Pobiera logi z wielu źródeł i organizuje je w kategorie: logi aplikacji Java/Kotlin, logi konsoli JavaScript WebView/React Native/Capacitor, logi natywne C/C++ NDK, logi systemowe (ActivityManager, PackageManager) oraz logi awarii (FATAL EXCEPTIONS, ANR, awarie natywne).

Obsługuje odpytywanie przyrostowe (`incrementalMode`), dzięki czemu otrzymujesz tylko logi od ostatniego wywołania — przydatne do ciągłego monitorowania bez zduplikowanych wpisów.

Filtrowanie logów wykorzystuje `adb logcat` z filtrowaniem opartym na PID pochodzącym z nazwy pakietu, zapewniając zwrócenie tylko logów z docelowej aplikacji.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| packageName | string | ✓ | — | Nazwa pakietu aplikacji, np. `com.example.myapp` |
| lines | number | | 200 | Maksymalna liczba wierszy logów na kategorię |
| logLevel | string | | `DEBUG` | Minimalny poziom: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Uwzględnij logi aplikacji Java/Kotlin |
| includeWebViewLogs | boolean | | true | Uwzględnij logi konsoli JS WebView/React Native |
| includeNativeLogs | boolean | | true | Uwzględnij logi natywne C/C++ NDK |
| includeSystemLogs | boolean | | true | Uwzględnij logi systemowe powiązane z aplikacją |
| includeCrashLogs | boolean | | true | Uwzględnij logi awarii i ślady stosu |
| since | string | | — | Zwróć tylko logi od tego znacznika czasu (np. `"MM-DD HH:MM:SS.mmm"` lub względnie jak `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Zwróć tylko logi od ostatniego wywołania tego narzędzia dla tego pakietu |
| clearBuffer | boolean | | false | Wyczyść bufor logcat przed odczytem |
| serial | string | | — | Numer seryjny urządzenia docelowego, gdy podłączonych jest wiele urządzeń |

## Uwagi

- Logi WebView mogą zawierać zduplikowane wpisy, jeśli zarówno `includeWebViewLogs`, jak i `includeAppLogs` są włączone.
- `incrementalMode` śledzi znacznik czasu ostatniego odpytania dla każdego pakietu w pamięci przez cały czas trwania sesji serwera MCP.
- Użyj `since` do jednorazowych zapytań historycznych; użyj `incrementalMode` do powtarzających się pętli odpytywania.

## Przykłady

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
