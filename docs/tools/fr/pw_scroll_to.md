# pw_scroll_to

Fait défiler un élément (ou la page) vers une position absolue en utilisant element.scrollTo().

## Description

Définit la position de défilement à des coordonnées x/y exactes. Si aucun sélecteur n'est fourni, fait défiler l'élément de défilement du document (défilement au niveau de la page). Utilise le moteur d'automatisation Playwright injecté dans le WebView.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Sélecteur CSS/Playwright de l'élément défilant (optionnel — par défaut la page) |
| x | number | | 0 | Position absolue de défilement horizontal en pixels |
| y | number | | 0 | Position absolue de défilement vertical en pixels |
| timeoutMs | number | | 30000 | Délai d'expiration CDP RPC en millisecondes |
| packageName | string | | — | Nom de package optionnel pour la sélection explicite du WebView |

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Définit une position absolue (contrairement à `pw_scroll` qui utilise un delta relatif)
- Utilisez `x: 0, y: 0` pour revenir en haut de la page

## Exemples

```json
{ "x": 0, "y": 0 }
```

```json
{ "selector": ".scroll-container", "x": 0, "y": 500 }
```
