# pw_scroll

Fait défiler un élément ou la page d'un delta relatif en utilisant element.scrollBy().

## Description

Utilise JavaScript `scrollBy()` pour faire défiler le contenu d'un WebView. Contrairement à `ui_swipe` qui utilise les gestes tactiles natifs ADB, cet outil fonctionne même lorsque CSS `touch-action` ou `pointer-events` bloquent les gestes de balayage natifs avant qu'ils n'atteignent le contenu du WebView. Si aucun sélecteur n'est fourni, fait défiler l'élément de défilement du document (défilement au niveau de la page).

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| x | number |  | `0` | Décalage de défilement horizontal (0 par défaut) |
| y | number |  | `0` | Décalage de défilement vertical (0 par défaut) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Fonctionne même lorsque CSS `touch-action` ou `pointer-events` bloque les gestes tactiles natifs
- Utilisez des valeurs positives pour défiler vers le bas/la droite, négatives vers le haut/la gauche
- Sans `selector`, fait défiler la page entière

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 0,
  "y": 300
}
```
<!-- TOOL_EXAMPLES_END -->
