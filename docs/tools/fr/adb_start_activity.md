# adb_start_activity

Démarrer une Activity Android via `adb shell am start`.

## Description

Lance une activity en utilisant des intents explicites (composant) ou implicites (action/données). Prend en charge les extras d'intent (chaîne, entier, booléen), les flags d'intent et l'attente jusqu'au lancement complet de l'activity.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| action | string |  | Action de l'intent, par ex. `android.intent.action.VIEW`. Utilisable seul ou avec `packageName`/`activity`. |
| component | string | ✓ | Nom du composant, p. ex. 'com.example/.MainActivity' |
| data | string |  | URI de données de l'intent, par ex. `https://example.com` ou `package:com.example.app`. |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés. |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
