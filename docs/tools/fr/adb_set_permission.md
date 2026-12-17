# adb_set_permission

Accorder ou révoquer une permission d'exécution Android pour une application installée.

## Description

Utilise `adb shell pm grant/revoke <package> <permission>` en interne. La permission doit être déclarée dans le `AndroidManifest.xml` de l'application. Cet outil ne fonctionne qu'avec les permissions de type `dangerous` (permissions d'exécution) ; les permissions normal et signature ne peuvent pas être modifiées de cette façon.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | `grant` pour accorder la permission, `revoke` pour la refuser |
| package | string | ✓ | Nom du package de l'application, par ex. `com.example.myapp` |
| permission | string | ✓ | Nom complet de la permission, par ex. `android.permission.CAMERA` |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
