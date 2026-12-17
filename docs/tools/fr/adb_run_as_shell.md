# adb_run_as_shell

Exécuter une commande shell sur l'appareil avec Android `run-as` (contexte UID de l'application).

## Description

Exécute une commande shell comme si elle était exécutée par l'application elle-même, dans son propre contexte UID. Utile pour lire les fichiers privés de l'application, accéder au stockage interne de l'application ou exécuter des binaires fournis avec l'application.

> **Note** : `run-as` ne fonctionne qu'avec les applications déboguables. Les builds de production ou les applications système peuvent le refuser.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| command | string | ✓ | Commande shell à exécuter dans le contexte run-as |
| package | string | ✓ | Nom du package Android à utiliser, par ex. `com.example.myapp` |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "command": "ls files"
}
```
<!-- TOOL_EXAMPLES_END -->
