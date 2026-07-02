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

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| selector | string | (ou x/y) | Sélecteur XPath pour trouver l'élément |
| x | number | (ou selector) | Coordonnée X pour un tap direct |
| y | number | (ou selector) | Coordonnée Y pour un tap direct |
| serial | string | | Numéro de série optionnel de l'appareil |

## Exemples

```json
{ "selector": "//node[@text='Login']" }
```

```json
{ "x": 540, "y": 960 }
```
