# pw_press

Appuyer sur une touche du clavier dans le contexte d'un élément sélectionné dans le WebView.

## Description

Localise l'élément via le moteur d'automatisation Playwright injecté et appuie sur la touche de clavier spécifiée. Utile pour soumettre des formulaires (Enter), basculer des cases à cocher (Space) ou déclencher des raccourcis clavier.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| selector | string | ✓ | — | Sélecteur de style Playwright pour l'élément cible |
| key | string | ✓ | — | Touche de clavier à appuyer (par ex. `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| timeout | number | | défaut navigateur | Délai d'attente de l'opération Playwright en millisecondes |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Exemples

```json
{ "selector": "input[type='text']", "key": "Enter" }
```

```json
{ "selector": "#search", "key": "Escape" }
```
