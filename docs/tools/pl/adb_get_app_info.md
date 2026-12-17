# adb_get_app_info

Pobierz szczegółowe informacje o zainstalowanej aplikacji Android.

## Opis

Zwraca nazwę wersji, kod wersji, ścieżkę instalacji, katalog danych, podzielone pliki APK oraz zadeklarowane uprawnienia. Wykorzystuje `adb shell dumpsys package` i `adb shell pm path` pod spodem.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| package | string | ✓ | Nazwa pakietu aplikacji, np. `com.example.myapp` |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
