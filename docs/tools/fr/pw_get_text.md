# pw_get_text

Obtenir le contenu textuel d'un élément dans le WebView.

## Description

Localise l'élément via le moteur d'automatisation Playwright injecté et renvoie son contenu textuel complet (`element.textContent`), débarrassé des espaces de début et de fin.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| selector | string | ✓ | — | Sélecteur de style Playwright |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Exemples

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
