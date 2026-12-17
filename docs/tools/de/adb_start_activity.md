# adb_start_activity

Eine Android-Activity über `adb shell am start` starten.

## Beschreibung

Startet eine Activity mit expliziten (Komponente) oder impliziten (Aktion/Daten) Intents. Unterstützt Intent-Extras (String, Integer, Boolean), Intent-Flags und das Warten bis die Activity vollständig gestartet wurde.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| action | string |  | Intent-Aktion, z. B. `android.intent.action.VIEW`. Alleine oder zusammen mit `packageName`/`activity` verwendbar. |
| component | string | ✓ | Komponentenname, z. B. 'com.example/.MainActivity' |
| data | string |  | Intent-Daten-URI, z. B. `https://example.com` oder `package:com.example.app`. |
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind. |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
