# ui_launch_app

Lancer une application sur l'appareil Android par nom de package.

## Description

Démarre l'application donnée en utilisant le gestionnaire de packages pour trouver et lancer son activity de lanceur principale. Équivalent à taper sur l'icône de l'application sur l'écran d'accueil.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Nom du package de l'application à lancer, par ex. `com.example.myapp` |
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
