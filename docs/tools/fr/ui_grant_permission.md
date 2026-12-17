# ui_grant_permission

Accorder une permission d'exécution à une application via un dialogue système ou ADB.

## Description

Tente d'accorder une permission d'exécution à une application. Cherche d'abord à trouver et cliquer sur le bouton approprié dans un dialogue de permission visible. Si aucun dialogue n'est présent, utilise `adb shell pm grant` comme solution de repli.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Nom du package de l'application, par ex. `com.example.myapp` |
| permission | string | ✓ | Nom complet de la permission, par ex. `android.permission.CAMERA` |
| serial | string |  | Numéro de série optionnel de l'appareil |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```
<!-- TOOL_EXAMPLES_END -->
