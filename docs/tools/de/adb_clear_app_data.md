# adb_clear_app_data

App-Benutzerdaten und Cache mit `adb shell pm clear` löschen.

## Beschreibung

Entspricht dem Navigieren zu **Einstellungen → Apps → [App] → Speicher löschen**. Die App wird in ihren Werkszustand zurückgesetzt: Alle Dateien, Datenbanken, SharedPreferences und der Cache werden gelöscht. Die App wird nicht deinstalliert; sie bleibt installiert, jedoch ohne Benutzerdaten.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| package | string | ✓ | Paketname der zu löschenden App, z. B. `com.example.myapp` |
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Diese Aktion ist irreversibel — alle App-Daten werden dauerhaft gelöscht.
- Die App wird vor dem Löschen nicht gestoppt; Android erledigt dies automatisch.

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
