# adb_install

Zainstaluj plik APK na podłączonym urządzeniu Android.

## Opis

Instaluje podany APK używając `adb install`. Obsługuje reinstalację ponad istniejącą wersją (z zachowaniem danych) oraz automatyczne nadawanie wszystkich uprawnień uruchomieniowych w czasie instalacji.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| apkPath | string | ✓ | Ścieżka do pliku APK do zainstalowania |
| replace | boolean |  | Zainstaluj ponownie, jeśli już zainstalowane (zachowuje dane) |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "apkPath": "/path/to/app-debug.apk"
}
```
<!-- TOOL_EXAMPLES_END -->
