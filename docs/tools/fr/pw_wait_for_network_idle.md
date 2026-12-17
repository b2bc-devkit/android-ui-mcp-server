# pw_wait_for_network_idle

Attendre que le WebView n'ait plus de requêtes XHR ou fetch en attente.

## Description

Surveille les requêtes réseau actives du WebView connecté et se résout une fois qu'il n'y a plus de requêtes XHR ou fetch en attente pendant la durée d'inactivité spécifiée. Utile pour attendre après une navigation de page ou des actions qui déclenchent une activité réseau.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| timeout | number | | 10000 | Temps maximum d'attente en millisecondes |
| idleTime | number | | 500 | Durée minimum sans requête en attente pour considérer le réseau comme inactif (ms) |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Notes

- Surveille uniquement XHR et fetch — ne suit pas les WebSockets ou autres protocoles
- À utiliser après une navigation ou des clics de bouton qui déclenchent des appels API
- Augmentez `timeout` pour des conditions réseau lentes

## Exemples

```json
{}
```

```json
{ "timeout": 15000, "idleTime": 1000 }
```
