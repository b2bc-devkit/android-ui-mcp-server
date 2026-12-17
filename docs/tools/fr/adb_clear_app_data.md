# adb_clear_app_data

Effacer les données utilisateur et le cache d'une application avec `adb shell pm clear`.

## Description

Équivalent à aller dans **Paramètres → Applications → [App] → Effacer le stockage**. L'application est réinitialisée à son état d'usine : tous les fichiers, bases de données, SharedPreferences et cache sont supprimés. L'application n'est pas désinstallée ; elle reste installée sans données utilisateur.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| packageName | string | ✓ | Nom du package de l'application à effacer, par ex. `com.example.myapp` |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Notes

- Cette action est irréversible — toutes les données de l'application seront définitivement supprimées.
- L'application ne sera pas arrêtée avant l'effacement ; Android gère cela automatiquement.

## Exemples

```json
{ "packageName": "com.example.myapp" }
```
