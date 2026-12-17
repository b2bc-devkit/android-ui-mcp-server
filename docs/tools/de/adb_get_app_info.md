# adb_get_app_info

Detaillierte Informationen über eine installierte Android-App abrufen.

## Beschreibung

Gibt Versionsname, Versionscode, Installationspfad, Datenverzeichnis, Split-APKs und deklarierte Berechtigungen zurück. Verwendet intern `adb shell dumpsys package` und `adb shell pm path`.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| package | string | ✓ | App-Paketname, z. B. `com.example.myapp` |
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
