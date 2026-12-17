# pw_query_selector_all

Trouver tous les éléments DOM correspondant à un sélecteur de style Playwright dans le WebView.

## Description

Utilise le moteur d'automatisation Playwright injecté pour localiser tous les éléments correspondant au sélecteur. Renvoie une liste d'éléments avec leurs propriétés, attributs et rectangles de délimitation.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| selector | string | ✓ | — | Sélecteur de style Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Exemples

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
