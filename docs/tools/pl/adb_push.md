# adb_push

Wyślij plik z maszyny lokalnej na podłączone urządzenie Android.

## Opis

Przesyła lokalny plik do systemu plików urządzenia używając `adb push`.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Lokalna ścieżka pliku do wysłania |
| remotePath | string | ✓ | Zdalna ścieżka na urządzeniu, gdzie plik ma zostać zapisany |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
