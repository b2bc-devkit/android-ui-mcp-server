# pw_find_interactive

Trouve les éléments interactifs avec des métadonnées optionnelles de gestionnaire React.

## Description

Recherche tous les éléments interactifs (boutons, champs de saisie, liens, cibles de menu contextuel) dans le WebView, extrait leur chemin CSS, leur rectangle englobant et leurs types de gestionnaires React, puis filtre selon la catégorie demandée. Utile pour découvrir ce qui peut être cliqué ou recevoir le focus dans un WebView sans inspecter manuellement le DOM.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Retourne les métadonnées des gestionnaires React (par ex. `onClick`, `onMouseDown`) lorsque disponibles
- Utilisez `filter` pour restreindre les résultats à un type d'élément spécifique

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
