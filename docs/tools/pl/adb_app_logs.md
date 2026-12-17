# adb_app_logs

Pobierz kompleksowe, skategoryzowane logi z aplikacji Android.

## Opis

Pobiera logi z wielu źródeł i organizuje je w kategorie: logi aplikacji Java/Kotlin, logi konsoli JavaScript WebView/React Native/Capacitor, logi natywne C/C++ NDK, logi systemowe (ActivityManager, PackageManager) oraz logi awarii (FATAL EXCEPTIONS, ANR, awarie natywne).

Obsługuje odpytywanie przyrostowe (`incrementalMode`), dzięki czemu otrzymujesz tylko logi od ostatniego wywołania — przydatne do ciągłego monitorowania bez zduplikowanych wpisów.

Filtrowanie logów wykorzystuje `adb logcat` z filtrowaniem opartym na PID pochodzącym z nazwy pakietu, zapewniając zwrócenie tylko logów z docelowej aplikacji.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| count | number |  | Maksymalna liczba wierszy logów na kategorię |
| package | string | ✓ | Nazwa pakietu aplikacji, np. `com.example.myapp` |
| serial | string |  | Numer seryjny urządzenia docelowego, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Logi WebView mogą zawierać zduplikowane wpisy, jeśli zarówno `includeWebViewLogs`, jak i `includeAppLogs` są włączone.
- `incrementalMode` śledzi znacznik czasu ostatniego odpytania dla każdego pakietu w pamięci przez cały czas trwania sesji serwera MCP.
- Użyj `since` do jednorazowych zapytań historycznych; użyj `incrementalMode` do powtarzających się pętli odpytywania.

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
