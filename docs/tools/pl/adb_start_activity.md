# adb_start_activity

Uruchom Android Activity przez `adb shell am start`.

## Opis

Uruchamia activity używając intentów jawnych (komponent) lub niejawnych (akcja/dane). Obsługuje dodatki intentu (string, integer, boolean), flagi intentu oraz oczekiwanie na pełne uruchomienie activity.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| action | string |  | Akcja intentu, np. `android.intent.action.VIEW`. Użyj samodzielnie lub razem z `packageName`/`activity`. |
| component | string | ✓ | Nazwa komponentu, np. 'com.example/.MainActivity' |
| data | string |  | URI danych intentu, np. `https://example.com` lub `package:com.example.app`. |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń. |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
