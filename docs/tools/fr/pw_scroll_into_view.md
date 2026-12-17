# pw_scroll_into_view

Fait défiler un élément dans la zone de visualisation visible en utilisant element.scrollIntoView().

## Description

Fait défiler l'élément correspondant vers le centre de la zone de visualisation avec un comportement fluide. Utile pour amener des éléments hors écran dans la vue avant d'interagir avec eux. Utilise le moteur d'automatisation Playwright injecté dans le WebView.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur CSS/Playwright de l'élément à faire défiler dans la vue |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Fait défiler l'élément vers le centre de la zone de visualisation avec un comportement fluide
- Utile avant de cliquer ou d'inspecter des éléments hors écran

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
