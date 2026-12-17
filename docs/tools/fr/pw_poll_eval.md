# pw_poll_eval

Exécute pw_eval de manière répétée jusqu'à ce que la condition d'arrêt soit remplie ou que maxIterations soit atteint.

## Description

Évalue de manière répétée une expression JavaScript dans un WebView jusqu'à ce qu'une condition d'arrêt soit remplie ou que `maxIterations` soit atteint. La condition d'arrêt est une expression booléenne JavaScript évaluée avec une variable locale `result` de l'itération courante. Utile pour attendre des changements d'état asynchrones qui ne peuvent pas être observés via une seule évaluation.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | Expression JavaScript exécutée à chaque itération |
| intervalMs | number |  | `500` | Délai entre les itérations en millisecondes |
| serial | string |  | — | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| timeoutMs | number |  | `5000` | Délai d'expiration RPC par itération pour l'évaluation |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- L'expression `stopCondition` a accès à une variable locale `result` liée à la valeur de l'itération courante
- Utilisez `returnAll: true` pour examiner l'historique complet du sondage

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "expression": "document.readyState"
}
```
<!-- TOOL_EXAMPLES_END -->
