# adb_set_permission

Nadaj lub cofnij uprawnienie uruchomieniowe Android dla zainstalowanej aplikacji.

## Opis

Wykorzystuje `adb shell pm grant/revoke <package> <permission>` pod spodem. Uprawnienie musi być zadeklarowane w pliku `AndroidManifest.xml` aplikacji. To narzędzie działa tylko z uprawnieniami typu `dangerous` (uprawnienia uruchomieniowe); uprawnień normalnych i podpisowych nie można zmienić w ten sposób.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| packageName | string | ✓ | — | Nazwa pakietu aplikacji, np. `com.example.myapp` |
| permission | string | ✓ | — | Pełna nazwa uprawnienia, np. `android.permission.CAMERA` |
| action | string | | `grant` | `grant` aby nadać uprawnienie, `revoke` aby je cofnąć |
| serial | string | | — | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Przykłady

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
