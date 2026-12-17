# adb_broadcast_intent

Envoyer un broadcast intent Android via `adb shell am broadcast`.

## Description

Envoie un broadcast intent à une application ou à tout le système. Utile pour déclencher des événements système, tester des broadcast receivers ou invoquer des fonctionnalités cachées exposées via des intents.

Prend en charge les extras de type chaîne, entier, booléen et flottant.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| action | string | ✓ | — | Action de l'intent, par ex. `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | Package cible pour restreindre le broadcast |
| component | string | | — | Composant explicite, par ex. `com.example.app/.MyReceiver` |
| extras | object | | — | Extras clé-valeur (chaînes, nombres, booléens) |
| serial | string | | — | Numéro de série de l'appareil cible lorsque plusieurs appareils sont connectés |

## Exemples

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
