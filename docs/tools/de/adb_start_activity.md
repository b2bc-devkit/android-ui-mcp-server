# adb_start_activity

Eine Android-Activity über `adb shell am start` starten.

## Beschreibung

Startet eine Activity mit expliziten (Komponente) oder impliziten (Aktion/Daten) Intents. Unterstützt Intent-Extras (String, Integer, Boolean), Intent-Flags und das Warten bis die Activity vollständig gestartet wurde.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| packageName | string | (oder action) | App-Paketname, z. B. `com.example.myapp`. Erforderlich, falls `action` nicht gesetzt ist. |
| activity | string | | Activity-Klassenname, z. B. `.MainActivity` oder `com.example.app.MainActivity`. Wird mit `packageName` zur Komponente kombiniert. |
| action | string | | Intent-Aktion, z. B. `android.intent.action.VIEW`. Alleine oder zusammen mit `packageName`/`activity` verwendbar. |
| data | string | | Intent-Daten-URI, z. B. `https://example.com` oder `package:com.example.app`. |
| extras | object | | Schlüssel-Wert-Paare, die als String-Extras übergeben werden. Zahlen werden als `--ei`, Booleans als `--ez` übergeben. |
| flags | string | | Intent-Flags als Hexadezimalwert, z. B. `0x10000000` (FLAG_ACTIVITY_NEW_TASK). |
| waitForLaunch | boolean | | Wenn `true`, wird das `-W`-Flag hinzugefügt, sodass der Befehl wartet, bis die Activity vollständig gestartet wurde. |
| serial | string | | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind. |

## Beispiele

Eine bestimmte Activity öffnen:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

Eine URL öffnen:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

App-Einstellungen öffnen:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

Extras übergeben:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
