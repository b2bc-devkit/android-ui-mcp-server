# adb_broadcast_intent

Envoyer un broadcast intent Android via `adb shell am broadcast`.

## Description

Envoie un broadcast intent à une application ou à tout le système. Utile pour déclencher des événements système, tester des broadcast receivers ou invoquer des fonctionnalités cachées exposées via des intents.

Prend en charge les extras de type chaîne, entier, booléen et flottant.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | Action de l'intent, par ex. `android.intent.action.BOOT_COMPLETED` |
| extra | string |  | Extra de chaîne facultatif au format 'key=value' (transmis via --es) |
| serial | string |  | Numéro de série de l'appareil cible lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
