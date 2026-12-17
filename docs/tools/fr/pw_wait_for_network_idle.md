# pw_wait_for_network_idle

Attendre que le WebView n'ait plus de requêtes XHR ou fetch en attente.

## Description

Surveille les requêtes réseau actives du WebView connecté et se résout une fois qu'il n'y a plus de requêtes XHR ou fetch en attente pendant la durée d'inactivité spécifiée. Utile pour attendre après une navigation de page ou des actions qui déclenchent une activité réseau.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| timeoutMs | number |  | `5000` | Temps maximum d'attente en millisecondes |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Surveille uniquement XHR et fetch — ne suit pas les WebSockets ou autres protocoles
- À utiliser après une navigation ou des clics de bouton qui déclenchent des appels API
- Augmentez `timeout` pour des conditions réseau lentes

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
