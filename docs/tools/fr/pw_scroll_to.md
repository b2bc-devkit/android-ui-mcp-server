# pw_scroll_to

Fait défiler un élément (ou la page) vers une position absolue en utilisant element.scrollTo().

## Description

Définit la position de défilement à des coordonnées x/y exactes. Si aucun sélecteur n'est fourni, fait défiler l'élément de défilement du document (défilement au niveau de la page). Utilise le moteur d'automatisation Playwright injecté dans le WebView.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| x | number | ✓ | Position absolue de défilement horizontal en pixels |
| y | number | ✓ | Position absolue de défilement vertical en pixels |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Définit une position absolue (contrairement à `pw_scroll` qui utilise un delta relatif)
- Utilisez `x: 0, y: 0` pour revenir en haut de la page

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 100,
  "y": 200
}
```
<!-- TOOL_EXAMPLES_END -->
