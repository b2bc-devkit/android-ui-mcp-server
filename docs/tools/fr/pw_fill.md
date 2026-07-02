# pw_fill

Remplir un élément de saisie avec une valeur en utilisant un sélecteur de style Playwright.

## Description

Localise un élément input/textarea dans le WebView connecté via le moteur d'automatisation Playwright injecté, l'efface, et saisit la valeur spécifiée.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| selector | string | ✓ | — | Sélecteur de style Playwright ciblant l'élément de saisie |
| value | string | ✓ | — | Valeur à remplir dans le champ |
| timeout | number | | défaut navigateur | Délai d'attente de l'opération Playwright en millisecondes |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes. Augmentez lorsque le WebView ou la page est lent à répondre |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Notes

- Efface la valeur existante avant de remplir
- Utilisez `pw_press` avec `Enter` après le remplissage pour soumettre les formulaires

## Exemples

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
