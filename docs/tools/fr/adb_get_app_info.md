# adb_get_app_info

Obtenir des informations détaillées sur une application Android installée.

## Description

Renvoie le nom de version, le code de version, le chemin d'installation, le répertoire de données, les APK scindés et les permissions déclarées. Utilise `adb shell dumpsys package` et `adb shell pm path` en interne.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| packageName | string | ✓ | Nom du package de l'application, par ex. `com.example.myapp` |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Exemples

```json
{ "packageName": "com.example.myapp" }
```
