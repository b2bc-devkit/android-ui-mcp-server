# pw_eval

Évaluer une expression JavaScript dans le contexte du WebView connecté.

## Description

Exécute du JavaScript dans le WebView via le moteur d'automatisation Playwright injecté. Les valeurs à expression unique sont transmises telles quelles. Le code multi-instructions ou le code contenant des déclarations de variables (`var`/`let`/`const`) ou des instructions `return` est automatiquement enveloppé dans une IIFE (`(function(){...})()`), sauf si l'expression commence déjà par une.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| expression | string | ✓ | — | Expression JavaScript à évaluer |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes. Augmentez pour les scripts qui produisent des résultats lentement |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Notes

- La valeur de retour est sérialisée en JSON
- Utilisez `pw_inject_script` pour des scripts plus complexes nécessitant `await` au niveau supérieur
- L'enveloppement automatique en IIFE gère la plupart des cas multi-instructions automatiquement

## Exemples

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
