# adb_uninstall

Eine Anwendung vom verbundenen Android-Gerät deinstallieren.

## Beschreibung

Entfernt die angegebene App vom Gerät mit `adb uninstall`. Optional werden die Daten- und Cache-Verzeichnisse der App nach der Deinstallation beibehalten.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| keepData | boolean |  | App-Daten- und Cache-Verzeichnisse nach der Deinstallation beibehalten |
| package | string | ✓ | Paketname der zu deinstallierenden App, z. B. `com.example.app` |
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
