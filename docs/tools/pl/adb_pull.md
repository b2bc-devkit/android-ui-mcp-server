# adb_pull

Pobierz plik z podłączonego urządzenia Android na maszynę lokalną.

## Opis

Przesyła plik z systemu plików urządzenia na ścieżkę lokalną używając `adb pull`.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Ścieżka lokalna, gdzie plik ma zostać zapisany |
| remotePath | string | ✓ | Ścieżka na urządzeniu, np. `/sdcard/DCIM/photo.jpg` |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
