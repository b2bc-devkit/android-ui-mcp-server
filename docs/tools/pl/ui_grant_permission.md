# ui_grant_permission

Nadaj aplikacji uprawnienie uruchomieniowe poprzez okno dialogowe systemu lub ADB.

## Opis

Próbuje nadać aplikacji uprawnienie uruchomieniowe. Najpierw próbuje znaleźć i kliknąć odpowiedni przycisk w widocznym oknie dialogowym uprawnień. Jeśli okno dialogowe nie jest widoczne, używa metody zastępczej `adb shell pm grant`.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| package | string | ✓ | Nazwa pakietu aplikacji, np. `com.example.myapp` |
| permission | string | ✓ | Pełna nazwa uprawnienia, np. `android.permission.CAMERA` |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```
<!-- TOOL_EXAMPLES_END -->
