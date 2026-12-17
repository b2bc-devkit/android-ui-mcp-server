# ui_screenshot_element

Prendre une capture d'écran d'un élément UI spécifique.

## Description

Capture uniquement la zone de l'écran occupée par l'élément UI identifié par le sélecteur XPath donné. Renvoie une image PNG encodée en base64 de la région de l'élément découpée.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série de l'appareil (facultatif) |
| xpath | string | ✓ | Sélecteur XPath pour identifier l'élément |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
