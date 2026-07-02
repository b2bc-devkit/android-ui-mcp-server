# adb_install

Eine APK-Datei auf dem verbundenen Android-Gerät installieren.

## Beschreibung

Installiert die angegebene APK mit `adb install`. Unterstützt die Neuinstallation über eine bestehende Version (mit Beibehaltung der Daten) und das automatische Gewähren aller Runtime-Berechtigungen zum Installationszeitpunkt.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| apkPath | string | ✓ | — | Pfad zur zu installierenden APK-Datei |
| reinstall | boolean | | false | Neu installieren, falls bereits installiert (Daten bleiben erhalten) |
| grantPermissions | boolean | | false | Alle Runtime-Berechtigungen während der Installation gewähren |
| serial | string | | — | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Beispiele

```json
{ "apkPath": "/path/to/app-debug.apk" }
```

```json
{
  "apkPath": "/path/to/app-debug.apk",
  "reinstall": true,
  "grantPermissions": true
}
```
