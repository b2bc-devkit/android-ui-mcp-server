# pw_poll_eval

Exécute pw_eval de manière répétée jusqu'à ce que la condition d'arrêt soit remplie ou que maxIterations soit atteint.

## Description

Évalue de manière répétée une expression JavaScript dans un WebView jusqu'à ce qu'une condition d'arrêt soit remplie ou que `maxIterations` soit atteint. La condition d'arrêt est une expression booléenne JavaScript évaluée avec une variable locale `result` de l'itération courante. Utile pour attendre des changements d'état asynchrones qui ne peuvent pas être observés via une seule évaluation.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| expression | string | yes | — | Expression JavaScript exécutée à chaque itération |
| stopCondition | string | yes | — | Expression booléenne JavaScript évaluée avec la variable locale `result` de l'itération courante |
| maxIterations | number | yes | — | Nombre maximum d'itérations de sondage |
| intervalMs | number | yes | — | Délai entre les itérations en millisecondes |
| returnAll | boolean | | false | Si true, retourne tous les résultats d'itération ; sinon uniquement le dernier |
| timeoutMs | number | | 30000 | Délai d'expiration RPC par itération pour l'évaluation |
| packageName | string | | — | Nom de package optionnel pour la sélection explicite du WebView |

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- L'expression `stopCondition` a accès à une variable locale `result` liée à la valeur de l'itération courante
- Utilisez `returnAll: true` pour examiner l'historique complet du sondage

## Exemples

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
