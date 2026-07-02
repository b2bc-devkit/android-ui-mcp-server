# adb_pull

Pobierz plik z podłączonego urządzenia Android na maszynę lokalną.

## Opis

Przesyła plik z systemu plików urządzenia na ścieżkę lokalną używając `adb pull`.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| remotePath | string | ✓ | Ścieżka na urządzeniu, np. `/sdcard/DCIM/photo.jpg` |
| localPath | string | ✓ | Ścieżka lokalna, gdzie plik ma zostać zapisany |
| serial | string | | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Przykłady

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
