# adb_clear_app_data

App-Benutzerdaten und Cache mit `adb shell pm clear` löschen.

## Beschreibung

Entspricht dem Navigieren zu **Einstellungen → Apps → [App] → Speicher löschen**. Die App wird in ihren Werkszustand zurückgesetzt: Alle Dateien, Datenbanken, SharedPreferences und der Cache werden gelöscht. Die App wird nicht deinstalliert; sie bleibt installiert, jedoch ohne Benutzerdaten.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Paketname der zu löschenden App, z. B. `com.example.myapp` |
| serial | string | | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Hinweise

- Diese Aktion ist irreversibel — alle App-Daten werden dauerhaft gelöscht.
- Die App wird vor dem Löschen nicht gestoppt; Android erledigt dies automatisch.

## Beispiele

```json
{ "packageName": "com.example.myapp" }
```
