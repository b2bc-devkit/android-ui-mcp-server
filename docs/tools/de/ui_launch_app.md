# ui_launch_app

Eine App auf dem Android-Gerät anhand des Paketnamens starten.

## Beschreibung

Startet die angegebene App über den Paketmanager, der die Haupt-Launcher-Activity findet und startet. Entspricht dem Tippen auf das App-Symbol auf dem Startbildschirm.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Paketname der zu startenden App, z. B. `com.example.myapp` |
| serial | string | | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Beispiele

```json
{ "packageName": "com.example.myapp" }
```
