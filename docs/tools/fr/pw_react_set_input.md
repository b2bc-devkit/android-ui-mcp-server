# pw_react_set_input

Définit une valeur dans un champ de saisie contrôlé par React en utilisant le setter natif et en émettant les événements input/change.

## Description

Définit une valeur dans un champ de saisie contrôlé par React en utilisant le setter de valeur natif et en émettant les événements `input`/`change` pour déclencher les mises à jour d'état de React. Cela contourne le système d'événements synthétiques de React et met à jour directement la valeur du champ de saisie DOM sous-jacent, ce qui est nécessaire pour les composants contrôlés par React qui ignorent les assignations programmatiques de `value` effectuées via une mutation DOM standard.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur CSS de l'élément de saisie cible |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| value | string | ✓ | Valeur à définir dans le champ de saisie |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Utilise le setter de valeur natif pour contourner la protection de champ contrôlé de React
- Émet les événements `input` et `change` par défaut pour déclencher les mises à jour d'état de React
- Utilisez `events` pour personnaliser les événements émis après la définition de la valeur

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "input[name='email']",
  "value": "user@example.com"
}
```
<!-- TOOL_EXAMPLES_END -->
