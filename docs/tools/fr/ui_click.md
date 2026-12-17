# ui_click

Cliquer sur un élément UI sur l'appareil Android.

## Description

Clique sur un élément UI identifié par un sélecteur XPath, ou tape à des coordonnées d'écran spécifiques. Les sélecteurs XPath sont évalués par rapport au dump en direct de la hiérarchie UI d'UIAutomator2.

### Modèles XPath courants

| Modèle | Exemple |
|--------|---------|
| Par texte | `//node[@text='Button Text']` |
| Par resource ID | `//node[@resource-id='com.example:id/submit']` |
| Par classe | `//node[@class='android.widget.Button']` |
| Par content-desc | `//node[@content-desc='Menu']` |
| Combiné | `//node[@class='android.widget.Button' and @text='OK']` |
| Contient du texte | `//node[contains(@text, 'Hello')]` |

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil |
| x | number |  | Coordonnée X pour un tap direct |
| xpath | string |  | Sélecteur XPath pour trouver l'élément |
| y | number |  | Coordonnée Y pour un tap direct |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
