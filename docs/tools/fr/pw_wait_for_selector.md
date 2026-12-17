# pw_wait_for_selector

Attendre qu'un élément correspondant à un sélecteur de style Playwright apparaisse dans le WebView.

## Description

Utilise le moteur d'automatisation Playwright injecté pour interroger jusqu'à ce que l'élément spécifié soit dans l'état souhaité (`attached` ou `visible`). Lève une exception si le délai d'attente est atteint.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| selector | string | ✓ | — | Sélecteur de style Playwright |
| timeout | number | | défaut navigateur | Délai d'attente de l'opération Playwright en millisecondes |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes. Augmentez lorsque le WebView ou la page est lent à répondre |
| state | string | | — | `attached` ou `visible`. Par défaut, utilise la valeur par défaut de Playwright (`visible`) |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Notes

- `attached` — l'élément existe dans le DOM (peut être caché)
- `visible` — l'élément est visible dans la fenêtre d'affichage

## Exemples

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
