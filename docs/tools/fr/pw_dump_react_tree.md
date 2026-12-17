# pw_dump_react_tree

Alias pour le vidage de l'arbre React avec rootSelector/maxDepth/includeProps optionnels. Retourne un résumé lisible de l'arbre.

## Description

Vide l'arbre des composants React sous forme de résumé textuel lisible. Délègue à `pw_get_react_tree` et rend le résultat avec des props optionnelles. Utile pour comprendre la hiérarchie des composants d'un WebView basé sur React sans inspecter manuellement les fibers.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string |  | Sélecteur CSS de l'élément racine (facultatif — corps du document par défaut) |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Utilisez `maxDepth` pour limiter la profondeur de parcours des grands arbres
- Utilisez `includeProps` pour faire apparaître des valeurs de props spécifiques dans la sortie

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
