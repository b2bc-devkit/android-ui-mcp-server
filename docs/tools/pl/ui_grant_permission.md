# ui_grant_permission

Nadaj aplikacji uprawnienie uruchomieniowe poprzez okno dialogowe systemu lub ADB.

## Opis

Próbuje nadać aplikacji uprawnienie uruchomieniowe. Najpierw próbuje znaleźć i kliknąć odpowiedni przycisk w widocznym oknie dialogowym uprawnień. Jeśli okno dialogowe nie jest widoczne, używa metody zastępczej `adb shell pm grant`.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| packageName | string | ✓ | Nazwa pakietu aplikacji, np. `com.example.myapp` |
| permission | string | ✓ | Pełna nazwa uprawnienia, np. `android.permission.CAMERA` |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.ACCESS_FINE_LOCATION"
}
```
