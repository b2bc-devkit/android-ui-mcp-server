# ui_click_by_text

Cliquer sur un élément UI natif en correspondant son texte visible.

## Description

Recherche dans la hiérarchie UI actuelle un élément dont le texte ou la description de contenu correspond à la chaîne donnée, puis clique dessus. Prend en charge la correspondance exacte et partielle du texte.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| text | string | ✓ | — | Texte à correspondre |
| exact | boolean | | true | Si `true`, le texte doit correspondre exactement. Si `false`, une correspondance partielle est utilisée. |
| includeContentDescription | boolean | | true | Rechercher également dans `contentDescription` / l'étiquette d'accessibilité |
| clickableOnly | boolean | | true | Ne correspondre qu'aux éléments marqués comme cliquables |
| serial | string | | — | Numéro de série optionnel de l'appareil |

## Exemples

Correspondance exacte :
```json
{ "text": "Sign In" }
```

Correspondance partielle :
```json
{ "text": "Sign", "exact": false }
```
