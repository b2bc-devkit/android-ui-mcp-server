# ui_set_clipboard

Définir le contenu du presse-papiers Android avec une valeur de texte donnée.

## Description

Écrit le texte donné dans le presse-papiers de l'appareil. Le texte peut ensuite être collé par l'utilisateur ou par automatisation via Ctrl+V / `ui_press_key paste`.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série de l'appareil lorsque plusieurs appareils sont connectés (facultatif) |
| text | string | ✓ | Texte à écrire dans le presse-papiers |
<!-- TOOL_PARAMETERS_END -->

## Exemples

```json
{ "text": "Hello from clipboard!" }
```
