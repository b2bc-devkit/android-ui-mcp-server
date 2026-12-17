# adb_broadcast_intent

Einen Android-Broadcast-Intent über `adb shell am broadcast` senden.

## Beschreibung

Sendet einen Broadcast-Intent an eine App oder das gesamte System. Nützlich zum Auslösen von Systemereignissen, Testen von Broadcast-Receivern oder Aufrufen versteckter Funktionen, die über Intents verfügbar gemacht werden.

Unterstützt String-, Integer-, Boolean- und Float-Extras.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| action | string | ✓ | Intent-Aktion, z. B. `android.intent.action.BOOT_COMPLETED` |
| extra | string |  | Optionaler String-Extra im Format 'key=value' (wird über --es übergeben) |
| serial | string |  | Seriennummer des Zielgeräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
