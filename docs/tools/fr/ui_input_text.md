# ui_input_text

Saisir du texte dans le champ de saisie actuellement focalisé ou sélectionné.

## Description

Envoie une saisie de texte à l'appareil. Peut cibler un élément spécifique par sélecteur, ou saisir dans le champ actuellement focalisé si aucun sélecteur n'est fourni.

Prend en charge la saisie Android native et la saisie dans le DOM WebView. En mode WebView, définit l'attribut value et déclenche les événements input/change.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil |
| text | string | ✓ | Texte à saisir |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
