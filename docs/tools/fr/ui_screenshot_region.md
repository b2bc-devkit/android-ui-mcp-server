# ui_screenshot_region

Capturer une capture d'écran d'une région spécifique de l'écran.

## Description

Prend une capture d'écran de l'écran complet et la découpe selon la région en pixels spécifiée. Renvoie une image PNG encodée en base64. Utile pour capturer des zones spécifiques sans avoir besoin d'un sélecteur d'élément UI.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| height | number | ✓ | Hauteur de la région en pixels |
| serial | string |  | Numéro de série de l'appareil (facultatif) |
| width | number | ✓ | Largeur de la région en pixels |
| x | number | ✓ | Bord gauche de la région en pixels |
| y | number | ✓ | Bord supérieur de la région en pixels |
<!-- TOOL_PARAMETERS_END -->

## Exemples

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
