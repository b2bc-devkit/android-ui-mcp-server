# pw_dump_react_tree

Alias pour le vidage de l'arbre React avec rootSelector/maxDepth/includeProps optionnels. Retourne un résumé lisible de l'arbre.

## Description

Vide l'arbre des composants React sous forme de résumé textuel lisible. Délègue à `pw_get_react_tree` et rend le résultat avec des props optionnelles. Utile pour comprendre la hiérarchie des composants d'un WebView basé sur React sans inspecter manuellement les fibers.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| rootSelector | string | | — | Sélecteur racine optionnel (actuellement informatif ; le parcours commence à partir des racines React détectées) |
| maxDepth | number | | 10 | Profondeur maximale de parcours |
| includeProps | string[] | | — | Liste optionnelle de noms de props à inclure dans la sortie textuelle |
| timeoutMs | number | | 30000 | Délai d'expiration CDP RPC en millisecondes |
| packageName | string | | — | Nom de package optionnel pour la sélection explicite du WebView |

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Utilisez `maxDepth` pour limiter la profondeur de parcours des grands arbres
- Utilisez `includeProps` pour faire apparaître des valeurs de props spécifiques dans la sortie

## Exemples

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 20, "includeProps": ["onClick", "disabled"] }
```
