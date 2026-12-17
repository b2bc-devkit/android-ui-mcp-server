# ui_scroll_to

Faire défiler l'écran ou un conteneur défilant pour amener un élément dans la vue.

## Description

Fait défiler dans la direction spécifiée jusqu'à ce que l'élément cible soit visible, ou fait défiler vers un élément spécifique identifié par un sélecteur. Prend en charge les conteneurs UI natifs défilants.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série de l'appareil (facultatif) |
| xpath | string | ✓ | Sélecteur XPath de l'élément cible vers lequel faire défiler |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
