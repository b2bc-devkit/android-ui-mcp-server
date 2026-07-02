# adb_uninstall

Désinstaller une application de l'appareil Android connecté.

## Description

Supprime l'application spécifiée de l'appareil avec `adb uninstall`. Optionnellement, conserve les répertoires de données et de cache de l'application après la désinstallation.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| packageName | string | ✓ | — | Nom du package de l'application à désinstaller, par ex. `com.example.app` |
| keepData | boolean | | false | Conserver les répertoires de données et de cache de l'application après la désinstallation |
| serial | string | | — | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Exemples

```json
{ "packageName": "com.example.app" }
```

```json
{ "packageName": "com.example.app", "keepData": true }
```
