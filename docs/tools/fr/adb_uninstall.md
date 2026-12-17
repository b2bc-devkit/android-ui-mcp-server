# adb_uninstall

Désinstaller une application de l'appareil Android connecté.

## Description

Supprime l'application spécifiée de l'appareil avec `adb uninstall`. Optionnellement, conserve les répertoires de données et de cache de l'application après la désinstallation.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| keepData | boolean |  | Conserver les répertoires de données et de cache de l'application après la désinstallation |
| package | string | ✓ | Nom du package de l'application à désinstaller, par ex. `com.example.app` |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
