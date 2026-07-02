# pw_click

Cliquer sur un élément dans un WebView avec un sélecteur de style Playwright.

## Description

Localise l'élément via le moteur d'automatisation Playwright injecté, puis clique dessus. Prend en charge tous les types de sélecteurs Playwright, y compris CSS, XPath, texte et sélecteurs de rôle.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| selector | string | ✓ | — | Sélecteur de style Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| timeout | number | | défaut navigateur | Délai d'attente de l'opération Playwright en millisecondes |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes. Augmentez lorsque le WebView ou la page est lent à répondre |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Notes

- Nécessite une connexion WebView active (utilisez `ui_webview connect` ou n'importe quel outil `pw_*` d'abord)
- Utilisez `timeout` pour contrôler le temps d'attente de Playwright pour que l'élément soit cliquable
- Utilisez `timeoutMs` pour contrôler le temps d'attente de la réponse du script injecté

## Exemples

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
