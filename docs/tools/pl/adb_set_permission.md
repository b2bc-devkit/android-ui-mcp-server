# adb_set_permission

Nadaj lub cofnij uprawnienie uruchomieniowe Android dla zainstalowanej aplikacji.

## Opis

Wykorzystuje `adb shell pm grant/revoke <package> <permission>` pod spodem. Uprawnienie musi być zadeklarowane w pliku `AndroidManifest.xml` aplikacji. To narzędzie działa tylko z uprawnieniami typu `dangerous` (uprawnienia uruchomieniowe); uprawnień normalnych i podpisowych nie można zmienić w ten sposób.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| action | string | ✓ | `grant` aby nadać uprawnienie, `revoke` aby je cofnąć |
| package | string | ✓ | Nazwa pakietu aplikacji, np. `com.example.myapp` |
| permission | string | ✓ | Pełna nazwa uprawnienia, np. `android.permission.CAMERA` |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
