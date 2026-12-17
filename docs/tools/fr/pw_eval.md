# pw_eval

Évaluer une expression JavaScript dans le contexte du WebView connecté.

## Description

Exécute du JavaScript dans le WebView via le moteur d'automatisation Playwright injecté. Les valeurs à expression unique sont transmises telles quelles. Le code multi-instructions ou le code contenant des déclarations de variables (`var`/`let`/`const`) ou des instructions `return` est automatiquement enveloppé dans une IIFE (`(function(){...})()`), sauf si l'expression commence déjà par une.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| expression | string | ✓ | Expression JavaScript à évaluer |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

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
