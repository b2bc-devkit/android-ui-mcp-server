# ui_launch_app

Lancer une application sur l'appareil Android par nom de package.

## Description

Démarre l'application donnée en utilisant le gestionnaire de packages pour trouver et lancer son activity de lanceur principale. Équivalent à taper sur l'icône de l'application sur l'écran d'accueil.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| packageName | string | ✓ | Nom du package de l'application à lancer, par ex. `com.example.myapp` |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Exemples

```json
{ "packageName": "com.example.myapp" }
```
