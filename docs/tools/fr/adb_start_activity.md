# adb_start_activity

Démarrer une Activity Android via `adb shell am start`.

## Description

Lance une activity en utilisant des intents explicites (composant) ou implicites (action/données). Prend en charge les extras d'intent (chaîne, entier, booléen), les flags d'intent et l'attente jusqu'au lancement complet de l'activity.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| packageName | string | (ou action) | Nom du package de l'application, par ex. `com.example.myapp`. Requis sauf si `action` est défini. |
| activity | string | | Nom de la classe d'activity, par ex. `.MainActivity` ou `com.example.app.MainActivity`. Combiné avec `packageName` pour former le composant. |
| action | string | | Action de l'intent, par ex. `android.intent.action.VIEW`. Utilisable seul ou avec `packageName`/`activity`. |
| data | string | | URI de données de l'intent, par ex. `https://example.com` ou `package:com.example.app`. |
| extras | object | | Paires clé-valeur à passer comme extras de chaîne. Les nombres sont passés comme `--ei`, les booléens comme `--ez`. |
| flags | string | | Flags d'intent en hexadécimal, par ex. `0x10000000` (FLAG_ACTIVITY_NEW_TASK). |
| waitForLaunch | boolean | | Si `true`, inclut le flag `-W` pour que la commande attende le lancement complet de l'activity. |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés. |

## Exemples

Ouvrir une activity spécifique :
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

Ouvrir une URL :
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

Ouvrir les paramètres de l'application :
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

Passer des extras :
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
