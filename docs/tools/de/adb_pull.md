# adb_pull

Eine Datei vom verbundenen Android-Gerät auf den lokalen Rechner übertragen.

## Beschreibung

Überträgt eine Datei aus dem Dateisystem des Geräts an einen lokalen Pfad mit `adb pull`.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| remotePath | string | ✓ | Pfad auf dem Gerät, z. B. `/sdcard/DCIM/photo.jpg` |
| localPath | string | ✓ | Lokaler Pfad, unter dem die Datei gespeichert werden soll |
| serial | string | | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Beispiele

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
