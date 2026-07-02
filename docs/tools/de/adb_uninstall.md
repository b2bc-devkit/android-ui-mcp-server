# adb_uninstall

Eine Anwendung vom verbundenen Android-Gerät deinstallieren.

## Beschreibung

Entfernt die angegebene App vom Gerät mit `adb uninstall`. Optional werden die Daten- und Cache-Verzeichnisse der App nach der Deinstallation beibehalten.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Paketname der zu deinstallierenden App, z. B. `com.example.app` |
| keepData | boolean | | false | App-Daten- und Cache-Verzeichnisse nach der Deinstallation beibehalten |
| serial | string | | — | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Beispiele

```json
{ "packageName": "com.example.app" }
```

```json
{ "packageName": "com.example.app", "keepData": true }
```
