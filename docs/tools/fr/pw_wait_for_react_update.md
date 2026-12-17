# pw_wait_for_react_update

Attendre qu'une mise à jour de React Fiber se produise dans le WebView connecté.

## Description

Écoute les événements de commit React Fiber via le moteur d'automatisation injecté. Se résout lorsqu'un cycle de mise à jour d'état/props React se termine. Utile pour synchroniser l'automatisation avec les changements d'état React asynchrones.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Sélecteur cible à observer pour le texte |
| serial | string |  | — | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| timeoutMs | number |  | `5000` | Délai d'attente RPC CDP en millisecondes. Doit être supérieur à `timeout` |
<!-- TOOL_PARAMETERS_END -->

## Notes

- `timeoutMs` doit toujours être supérieur à `timeout` pour éviter un délai d'attente CDP avant le délai d'attente Playwright
- Utile après avoir déclenché des actions qui provoquent des changements d'état React asynchrones (par ex., clics de bouton, appels API)

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
