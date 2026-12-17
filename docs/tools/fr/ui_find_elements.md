# ui_find_elements

Trouver tous les éléments UI correspondant à des critères donnés dans la hiérarchie de vue actuelle.

## Description

Recherche dans la hiérarchie UI d'UIAutomator2 (ou le DOM WebView) les éléments correspondant à un ou plusieurs critères. Prend en charge les filtres XPath, nom de classe, texte, resource ID, description de contenu, nom de package et cliquabilité.

Lorsque `webview: true`, interroge le DOM du WebView connecté avec un sélecteur CSS.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil (mode UI natif uniquement) |
| xpath | string | ✓ | Expression XPath brute. Les éléments sont des balises `<node>` : `//node[@class="..."]` |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
