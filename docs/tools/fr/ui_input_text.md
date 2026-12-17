# ui_input_text

Saisir du texte dans le champ de saisie actuellement focalisé ou sélectionné.

## Description

Envoie une saisie de texte à l'appareil. Peut cibler un élément spécifique par sélecteur, ou saisir dans le champ actuellement focalisé si aucun sélecteur n'est fourni.

Prend en charge la saisie Android native et la saisie dans le DOM WebView. En mode WebView, définit l'attribut value et déclenche les événements input/change.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| text | string | ✓ | Texte à saisir |
| selector | string | | Sélecteur XPath (natif) ou sélecteur CSS (WebView) à focaliser avant la saisie |
| webview | boolean | | Si `true`, saisir dans un élément du DOM WebView |
| serial | string | | Numéro de série optionnel de l'appareil |

## Exemples

Saisir dans le champ focalisé :
```json
{ "text": "hello@example.com" }
```

Cibler un élément spécifique :
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

Saisir dans le WebView :
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
