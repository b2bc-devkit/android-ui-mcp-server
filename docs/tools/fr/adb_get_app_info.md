# adb_get_app_info

Obtenir des informations détaillées sur une application Android installée.

## Description

Renvoie le nom de version, le code de version, le chemin d'installation, le répertoire de données, les APK scindés et les permissions déclarées. Utilise `adb shell dumpsys package` et `adb shell pm path` en interne.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Nom du package de l'application, par ex. `com.example.myapp` |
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
