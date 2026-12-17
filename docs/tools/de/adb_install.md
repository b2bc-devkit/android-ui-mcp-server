# adb_install

Eine APK-Datei auf dem verbundenen Android-Gerät installieren.

## Beschreibung

Installiert die angegebene APK mit `adb install`. Unterstützt die Neuinstallation über eine bestehende Version (mit Beibehaltung der Daten) und das automatische Gewähren aller Runtime-Berechtigungen zum Installationszeitpunkt.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| apkPath | string | ✓ | Pfad zur zu installierenden APK-Datei |
| replace | boolean |  | Neu installieren, falls bereits installiert (Daten bleiben erhalten) |
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "apkPath": "/path/to/app-debug.apk"
}
```
<!-- TOOL_EXAMPLES_END -->
