# ui_wait_for_element

Attendre qu'un élément UI apparaisse à l'écran.

## Description

Interroge jusqu'à ce que l'élément spécifié devienne visible ou que le délai d'attente soit atteint. Fonctionne à la fois en mode UIAutomator natif et en mode DOM WebView. Utile pour attendre après une navigation, un chargement de contenu ou des changements d'état asynchrones.

## Paramètres

| Paramètre | Type | Requis | Par défaut | Description |
|-----------|------|--------|------------|-------------|
| selector | string | ✓ | — | Natif : XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:`, ou texte simple. Sélecteur CSS lorsque `webview: true` |
| timeoutMs | number | | 10000 | Temps d'attente maximal en millisecondes |
| webview | boolean | | false | Si `true`, attend un sélecteur CSS dans le DOM WebView connecté |
| serial | string | | — | Numéro de série de l'appareil (facultatif) |

## Notes

- En mode WebView, `ui_webview connect` doit être appelé au préalable
- Renvoie les informations de l'élément (limites, attributs) en cas de succès
- Renvoie une erreur si le délai d'attente est atteint sans trouver l'élément

## Exemples

```json
{ "selector": "@id:loadingSpinner", "timeoutMs": 15000 }
```

```json
{ "selector": ".dashboard-content", "webview": true, "timeoutMs": 10000 }
```
