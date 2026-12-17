# pw_query_selector_all

Trouver tous les éléments DOM correspondant à un sélecteur de style Playwright dans le WebView.

## Description

Utilise le moteur d'automatisation Playwright injecté pour localiser tous les éléments correspondant au sélecteur. Renvoie une liste d'éléments avec leurs propriétés, attributs et rectangles de délimitation.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur de style Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
