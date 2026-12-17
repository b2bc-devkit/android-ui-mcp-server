# adb_get_app_info

Detaillierte Informationen über eine installierte Android-App abrufen.

## Beschreibung

Gibt Versionsname, Versionscode, Installationspfad, Datenverzeichnis, Split-APKs und deklarierte Berechtigungen zurück. Verwendet intern `adb shell dumpsys package` und `adb shell pm path`.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| packageName | string | ✓ | App-Paketname, z. B. `com.example.myapp` |
| serial | string | | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Beispiele

```json
{ "packageName": "com.example.myapp" }
```
