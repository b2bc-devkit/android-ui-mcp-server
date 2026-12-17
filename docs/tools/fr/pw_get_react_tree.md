# pw_get_react_tree

Obtenir l'arbre des composants React depuis le WebView connecté.

## Description

Parcourt l'arbre React Fiber via le moteur d'automatisation Playwright injecté et renvoie une représentation JSON de la hiérarchie des composants. Utile pour inspecter la structure, les props et l'état des composants React dans les applications Android hybrides ou basées sur React.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur CSS de l'élément à inspecter |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite que l'application utilise React dans le WebView
- Les grands arbres peuvent prendre plus de temps à sérialiser — augmentez `timeoutMs` en conséquence
- Utilisez `pw_select_react_component` pour ensuite interagir avec un composant spécifique

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
