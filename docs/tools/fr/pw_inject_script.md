# pw_inject_script

Injecter et exécuter du JavaScript dans le WebView connecté via le Chrome DevTools Protocol.

## Description

Exécute du code JavaScript arbitraire dans le contexte de la page du WebView en utilisant `Runtime.evaluate` de CDP. Prend en charge `await` pour les opérations asynchrones. Contrairement à `pw_eval`, le script est exécuté directement sans enveloppement IIFE, offrant un contrôle total sur le contexte d'exécution.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| script | string | ✓ | Code JavaScript à exécuter. Peut utiliser `await` |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Le script s'exécute dans le contexte de la page du WebView avec accès à `window`, `document`, etc.
- Prend en charge `await` au niveau supérieur (CDP gère l'évaluation asynchrone)
- La valeur de retour est sérialisée et renvoyée comme résultat

## Exemples

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
