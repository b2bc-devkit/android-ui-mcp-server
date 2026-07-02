# pw_scroll

Fait défiler un élément ou la page d'un delta relatif en utilisant element.scrollBy().

## Description

Utilise JavaScript `scrollBy()` pour faire défiler le contenu d'un WebView. Contrairement à `ui_swipe` qui utilise les gestes tactiles natifs ADB, cet outil fonctionne même lorsque CSS `touch-action` ou `pointer-events` bloquent les gestes de balayage natifs avant qu'ils n'atteignent le contenu du WebView. Si aucun sélecteur n'est fourni, fait défiler l'élément de défilement du document (défilement au niveau de la page).

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Sélecteur CSS/Playwright de l'élément défilant (optionnel — par défaut la page) |
| deltaX | number | | 0 | Delta de défilement horizontal en pixels (positif = vers la droite) |
| deltaY | number | | 0 | Delta de défilement vertical en pixels (positif = vers le bas) |
| timeoutMs | number | | 30000 | Délai d'expiration CDP RPC en millisecondes |
| packageName | string | | — | Nom de package optionnel pour la sélection explicite du WebView |

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Fonctionne même lorsque CSS `touch-action` ou `pointer-events` bloque les gestes tactiles natifs
- Utilisez des valeurs positives pour défiler vers le bas/la droite, négatives vers le haut/la gauche
- Sans `selector`, fait défiler la page entière

## Exemples

```json
{ "deltaY": 300 }
```

```json
{ "selector": ".scroll-container", "deltaY": 500 }
```

```json
{ "deltaY": -200 }
```
