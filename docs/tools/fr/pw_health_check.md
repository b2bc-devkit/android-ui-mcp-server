# pw_health_check

Vérifie l'état de réactivité du WebView et de la page.

## Description

Évalue une sonde de santé légère dans le WebView qui vérifie l'état de chargement de la page, la présence de React, la disponibilité du DOM, le titre et l'URL. Mesure le temps de réponse aller-retour. Utile pour diagnostiquer si le WebView est réactif avant d'exécuter d'autres outils `pw_*`.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | Nom de package optionnel pour la sélection explicite du WebView |
| timeoutMs | number | | 30000 | Délai d'expiration RPC en millisecondes |

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Retourne `pageLoaded`, `hasReact`, `domReady`, `title`, `url` et `lastResponseMs`
- Utilisez pour diagnostiquer pourquoi les outils `pw_*` expirent

## Exemples

```json
{}
```

```json
{ "packageName": "com.example.app" }
```
