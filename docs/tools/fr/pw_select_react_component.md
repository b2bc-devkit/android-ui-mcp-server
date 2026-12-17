# pw_select_react_component

Sélectionner un composant React dans le WebView avec un sélecteur react=.

## Description

Recherche et sélectionne un composant React dans le WebView connecté en utilisant la syntaxe de sélecteur `react=` de Playwright. Renvoie des informations sur l'instance du composant, ses props et son nœud DOM. Utile comme première étape avant d'interagir avec des éléments spécifiques à React.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| query | string | ✓ | — | Requête de sélecteur React au format `react=ComponentName[prop=value]` |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Notes

- Les noms de composants sont sensibles à la casse
- Les filtres de props (`[prop=value]`) sont optionnels
- Utilisez `pw_get_react_tree` d'abord pour découvrir les noms de composants

## Exemples

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
