# pw_scroll_into_view

Fait défiler un élément dans la zone de visualisation visible en utilisant element.scrollIntoView().

## Description

Fait défiler l'élément correspondant vers le centre de la zone de visualisation avec un comportement fluide. Utile pour amener des éléments hors écran dans la vue avant d'interagir avec eux. Utilise le moteur d'automatisation Playwright injecté dans le WebView.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| selector | string | yes | — | Sélecteur CSS/Playwright de l'élément à faire défiler dans la vue |
| timeoutMs | number | | 30000 | Délai d'expiration CDP RPC en millisecondes |
| packageName | string | | — | Nom de package optionnel pour la sélection explicite du WebView |

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Fait défiler l'élément vers le centre de la zone de visualisation avec un comportement fluide
- Utile avant de cliquer ou d'inspecter des éléments hors écran

## Exemples

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": ".list-item:nth-child(42)", "timeoutMs": 10000 }
```
