# pw_wait_for_react_update

Attendre qu'une mise à jour de React Fiber se produise dans le WebView connecté.

## Description

Écoute les événements de commit React Fiber via le moteur d'automatisation injecté. Se résout lorsqu'un cycle de mise à jour d'état/props React se termine. Utile pour synchroniser l'automatisation avec les changements d'état React asynchrones.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| timeout | number | | — | Temps maximum en millisecondes pour attendre une mise à jour React Fiber (côté Playwright) |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes. Doit être supérieur à `timeout` |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Notes

- `timeoutMs` doit toujours être supérieur à `timeout` pour éviter un délai d'attente CDP avant le délai d'attente Playwright
- Utile après avoir déclenché des actions qui provoquent des changements d'état React asynchrones (par ex., clics de bouton, appels API)

## Exemples

```json
{ "timeout": 5000, "timeoutMs": 10000 }
```
