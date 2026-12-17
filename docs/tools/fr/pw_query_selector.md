# pw_query_selector

Trouver le premier élément DOM correspondant à un sélecteur de style Playwright dans le WebView.

## Description

Utilise le moteur d'automatisation Playwright injecté pour localiser le premier élément correspondant au sélecteur. Renvoie les propriétés, les attributs et le rectangle de délimitation de l'élément.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur de style Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
