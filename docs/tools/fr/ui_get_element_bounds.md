# ui_get_element_bounds

Obtenir le rectangle de délimitation et les coordonnées du centre d'un élément UI.

## Description

Recherche dans la hiérarchie UI un élément correspondant aux critères donnés et renvoie ses limites à l'écran (`left`, `top`, `right`, `bottom`) et les coordonnées du centre (`centerX`, `centerY`).

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil |
| xpath | string | ✓ | XPath brut, par ex. `//node[@text="OK"]` |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
