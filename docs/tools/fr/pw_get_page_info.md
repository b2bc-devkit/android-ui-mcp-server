# pw_get_page_info

Obtient l'URL et le titre actuels de la page WebView connectée.

## Description

Contrairement à `pw_eval`, cet outil NE nécessite PAS d'évaluation JavaScript et fonctionne même lorsque Content-Security-Policy (CSP) bloque `unsafe-eval`. Il utilise la commande CDP `Page.getNavigationHistory`, qui est un appel DevTools privilégié. Retourne également `cspBlocking`, qui indique si la page utilise un CSP qui empêcherait les outils `pw_*` basés sur l'évaluation de fonctionner.

Utile pour :
- Détecter l'URL actuelle dans une SPA (application monopage) utilisant le routage par hash ou par historique
- Obtenir le titre de la page sans exécuter de JavaScript
- Diagnostiquer pourquoi les outils `pw_*` expirent (blocage CSP)

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- N'exécute pas de JavaScript — fonctionne même sous un CSP strict
- Retourne `url`, `title` et `cspBlocking`

## Exemples

```json
{}
```
