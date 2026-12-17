# adb_get_permissions

Wyświetl wszystkie uprawnienia zadeklarowane i wymagane przez pakiet, wraz ze statusem nadania.

## Opis

Zwraca wszystkie uprawnienia zadeklarowane w pliku `AndroidManifest.xml` aplikacji, czy każde z nich jest przyznane czy odmówione, oraz typ uprawnienia (`dangerous`, `normal`, `signature` lub `unknown`).

Przydatne do debugowania problemów związanych z uprawnieniami bez konieczności analizowania logcat.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| package | string | ✓ | Nazwa pakietu, np. `com.example.app` |
| serial | string |  | Numer seryjny urządzenia (opcjonalny, używa pierwszego urządzenia, jeśli pominięty) |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
