# pw_query_selector

Trouver le premier élément DOM correspondant à un sélecteur de style Playwright dans le WebView.

## Description

Utilise le moteur d'automatisation Playwright injecté pour localiser le premier élément correspondant au sélecteur. Renvoie les propriétés, les attributs et le rectangle de délimitation de l'élément.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| selector | string | ✓ | — | Sélecteur de style Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Exemples

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
