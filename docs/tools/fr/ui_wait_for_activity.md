# ui_wait_for_activity

Attendre qu'une Activity Android spécifique devienne l'Activity de premier plan.

## Description

Interroge l'Activity de premier plan à intervalles réguliers jusqu'à ce qu'elle corresponde au nom d'Activity attendu ou que le délai d'attente soit atteint. Utile pour attendre après un événement de navigation avant d'interagir avec le nouvel écran.

## Paramètres

| Paramètre | Type | Requis | Par défaut | Description |
|-----------|------|--------|------------|-------------|
| activity | string | ✓ | — | Nom de l'Activity à attendre, par ex. `com.example.app/.MainActivity` ou simplement `.MainActivity` |
| timeout | number | | 10000 | Temps d'attente maximal en millisecondes |
| interval | number | | 500 | Intervalle d'interrogation en millisecondes |
| serial | string | | — | Numéro de série de l'appareil (facultatif) |

## Exemples

```json
{
  "activity": "com.example.app/.DashboardActivity",
  "timeout": 15000
}
```
