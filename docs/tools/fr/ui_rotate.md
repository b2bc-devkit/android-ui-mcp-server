# ui_rotate

Faire pivoter l'écran de l'appareil.

## Description

Définit l'orientation de l'écran en mode portrait, paysage ou rotation automatique.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| direction | string | ✓ | Direction de rotation cible. Valeurs autorisées: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | Numéro de série de l'appareil (facultatif) |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
