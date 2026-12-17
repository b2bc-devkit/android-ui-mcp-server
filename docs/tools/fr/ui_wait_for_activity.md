# ui_wait_for_activity

Attendre qu'une Activity Android spécifique devienne l'Activity de premier plan.

## Description

Interroge l'Activity de premier plan à intervalles réguliers jusqu'à ce qu'elle corresponde au nom d'Activity attendu ou que le délai d'attente soit atteint. Utile pour attendre après un événement de navigation avant d'interagir avec le nouvel écran.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| activity | string | ✓ | Nom de l'Activity à attendre, par ex. `com.example.app/.MainActivity` ou simplement `.MainActivity` |
| serial | string |  | Numéro de série de l'appareil (facultatif) |
| timeoutMs | number |  | Temps d'attente maximal en millisecondes |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
