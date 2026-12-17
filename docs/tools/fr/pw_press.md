# pw_press

Appuyer sur une touche du clavier dans le contexte d'un élément sélectionné dans le WebView.

## Description

Localise l'élément via le moteur d'automatisation Playwright injecté et appuie sur la touche de clavier spécifiée. Utile pour soumettre des formulaires (Enter), basculer des cases à cocher (Space) ou déclencher des raccourcis clavier.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| key | string | ✓ | Touche de clavier à appuyer (par ex. `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "key": "Enter"
}
```
<!-- TOOL_EXAMPLES_END -->
