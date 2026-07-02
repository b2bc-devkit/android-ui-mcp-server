# adb_install

Zainstaluj plik APK na podłączonym urządzeniu Android.

## Opis

Instaluje podany APK używając `adb install`. Obsługuje reinstalację ponad istniejącą wersją (z zachowaniem danych) oraz automatyczne nadawanie wszystkich uprawnień uruchomieniowych w czasie instalacji.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| apkPath | string | ✓ | — | Ścieżka do pliku APK do zainstalowania |
| reinstall | boolean | | false | Zainstaluj ponownie, jeśli już zainstalowane (zachowuje dane) |
| grantPermissions | boolean | | false | Nadaj wszystkie uprawnienia uruchomieniowe podczas instalacji |
| serial | string | | — | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Przykłady

```json
{ "apkPath": "/path/to/app-debug.apk" }
```

```json
{
  "apkPath": "/path/to/app-debug.apk",
  "reinstall": true,
  "grantPermissions": true
}
```
