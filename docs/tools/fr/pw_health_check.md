# pw_health_check

Vérifie l'état de réactivité du WebView et de la page.

## Description

Évalue une sonde de santé légère dans le WebView qui vérifie l'état de chargement de la page, la présence de React, la disponibilité du DOM, le titre et l'URL. Mesure le temps de réponse aller-retour. Utile pour diagnostiquer si le WebView est réactif avant d'exécuter d'autres outils `pw_*`.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Retourne `pageLoaded`, `hasReact`, `domReady`, `title`, `url` et `lastResponseMs`
- Utilisez pour diagnostiquer pourquoi les outils `pw_*` expirent

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
