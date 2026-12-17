# pw_get_react_tree

Obtenir l'arbre des composants React depuis le WebView connecté.

## Description

Parcourt l'arbre React Fiber via le moteur d'automatisation Playwright injecté et renvoie une représentation JSON de la hiérarchie des composants. Utile pour inspecter la structure, les props et l'état des composants React dans les applications Android hybrides ou basées sur React.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| maxDepth | number | | — | Profondeur maximale de l'arbre des composants à parcourir |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes. Augmentez pour les grands arbres ou les WebViews lents |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Notes

- Nécessite que l'application utilise React dans le WebView
- Les grands arbres peuvent prendre plus de temps à sérialiser — augmentez `timeoutMs` en conséquence
- Utilisez `pw_select_react_component` pour ensuite interagir avec un composant spécifique

## Exemples

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 10, "timeoutMs": 60000 }
```
