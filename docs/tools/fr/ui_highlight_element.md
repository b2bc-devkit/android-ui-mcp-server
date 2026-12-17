# ui_highlight_element

Mettre en surbrillance visuellement un élément UI sur l'écran de l'appareil.

## Description

Dessine une superposition colorée ou une bordure sur un élément UI identifié par XPath. Utile pour le débogage par capture d'écran — prenez une capture d'écran après la surbrillance pour confirmer visuellement quel élément a été ciblé.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil |
| xpath | string | ✓ | Sélecteur XPath identifiant l'élément à mettre en surbrillance |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
