# ui_find_elements

Trouver tous les éléments UI correspondant à des critères donnés dans la hiérarchie de vue actuelle.

## Description

Recherche dans la hiérarchie UI d'UIAutomator2 (ou le DOM WebView) les éléments correspondant à un ou plusieurs critères. Prend en charge les filtres XPath, nom de classe, texte, resource ID, description de contenu, nom de package et cliquabilité.

Lorsque `webview: true`, interroge le DOM du WebView connecté avec un sélecteur CSS.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| xpath | string | | Expression XPath brute. Les éléments sont des balises `<node>` : `//node[@class="..."]` |
| className | string | | Nom de classe Android, par ex. `android.widget.Button` |
| text | string | | Correspondance de texte exacte |
| textContains | string | | Correspondance de texte partielle (sous-chaîne) |
| resourceId | string | | Resource ID, par ex. `com.example:id/submit` |
| contentDesc | string | | Description de contenu / étiquette d'accessibilité |
| packageName | string | | Filtre par nom de package, par ex. `com.example.app` |
| clickable | boolean | | Ne renvoyer que les éléments cliquables |
| maxResults | number | | Nombre maximum d'éléments à renvoyer (défaut : 50) |
| webview | boolean | | Rechercher dans le DOM du WebView connecté au lieu de l'UI native |
| cssSelector | string | | Sélecteur CSS pour le mode WebView (utilisé lorsque `webview: true`) |
| serial | string | | Numéro de série optionnel de l'appareil (mode UI natif uniquement) |

## Exemples

Trouver tous les boutons :
```json
{ "className": "android.widget.Button" }
```

Trouver par texte :
```json
{ "text": "Login" }
```

Trouver dans le WebView par CSS :
```json
{ "webview": true, "cssSelector": "button.submit" }
```
