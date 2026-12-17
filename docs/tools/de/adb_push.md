# adb_push

Eine Datei vom lokalen Rechner auf das verbundene Android-Gerät übertragen.

## Beschreibung

Überträgt eine lokale Datei in das Dateisystem des Geräts mit `adb push`.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Lokaler Pfad der zu übertragenden Datei |
| remotePath | string | ✓ | Remote-Pfad auf dem Gerät, unter dem die Datei gespeichert werden soll |
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
