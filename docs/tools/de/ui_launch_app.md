# ui_launch_app

Eine App auf dem Android-Gerät anhand des Paketnamens starten.

## Beschreibung

Startet die angegebene App über den Paketmanager, der die Haupt-Launcher-Activity findet und startet. Entspricht dem Tippen auf das App-Symbol auf dem Startbildschirm.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| package | string | ✓ | Paketname der zu startenden App, z. B. `com.example.myapp` |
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
