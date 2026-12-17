# pw_get_react_fiber_key

Découvre automatiquement le préfixe de clé fiber interne de React utilisé dans le WebView actuel.

## Description

React attache des propriétés internes comme `__reactProps$<key>` et `__reactFiber$<key>` aux éléments DOM, où `<key>` est une chaîne aléatoire qui change à chaque recompilation/réinstallation de l'application. Cet outil inspecte le premier enfant de `#root` (ou `document.body`) et retourne :
- `keys` : toutes les clés de propriétés internes de React trouvées sur l'élément
- `fiberKeyPrefix` : le suffixe aléatoire partagé (par ex. `abc123def`) qui peut être utilisé avec `pw_eval`

Un seul appel remplace le schéma de découverte manuelle `pw_eval`.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur de style Playwright |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Le préfixe de clé fiber change à chaque recompilation/réinstallation de l'application — relancez après avoir réinstallé l'application cible
- Utilisez le `fiberKeyPrefix` retourné avec `pw_eval` pour accéder aux structures internes de React

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
