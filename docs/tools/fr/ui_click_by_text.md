# ui_click_by_text

Cliquer sur un élément UI natif en correspondant son texte visible.

## Description

Recherche dans la hiérarchie UI actuelle un élément dont le texte ou la description de contenu correspond à la chaîne donnée, puis clique dessus. Prend en charge la correspondance exacte et partielle du texte.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil |
| text | string | ✓ | Texte à correspondre |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
