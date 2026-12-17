# adb_broadcast_intent

Einen Android-Broadcast-Intent über `adb shell am broadcast` senden.

## Beschreibung

Sendet einen Broadcast-Intent an eine App oder das gesamte System. Nützlich zum Auslösen von Systemereignissen, Testen von Broadcast-Receivern oder Aufrufen versteckter Funktionen, die über Intents verfügbar gemacht werden.

Unterstützt String-, Integer-, Boolean- und Float-Extras.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | Intent-Aktion, z. B. `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | Zielpaket zur Eingrenzung des Broadcasts |
| component | string | | — | Explizite Komponente, z. B. `com.example.app/.MyReceiver` |
| extras | object | | — | Schlüssel-Wert-Extras (Strings, Zahlen, Booleans) |
| serial | string | | — | Seriennummer des Zielgeräts, wenn mehrere Geräte verbunden sind |

## Beispiele

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
