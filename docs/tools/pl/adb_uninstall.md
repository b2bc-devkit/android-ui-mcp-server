# adb_uninstall

Odinstaluj aplikację z podłączonego urządzenia Android.

## Opis

Usuwa określoną aplikację z urządzenia używając `adb uninstall`. Opcjonalnie zachowuje katalogi danych i pamięci podręcznej aplikacji po odinstalowaniu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| keepData | boolean |  | Zachowaj katalogi danych i pamięci podręcznej aplikacji po odinstalowaniu |
| package | string | ✓ | Nazwa pakietu aplikacji do odinstalowania, np. `com.example.app` |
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
