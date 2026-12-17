# adb_logcat

Afficher les journaux bruts de l'appareil Android connecté.

## Description

Récupère la sortie récente de logcat, éventuellement filtrée par niveau de journal, nom de package ou une spécification de filtre logcat. Lorsque `packageName` est fourni et que `strict` est `true`, seuls les journaux du PID de cette application sont renvoyés.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| count | number |  | Nombre de lignes de journal récentes à récupérer |
| filter | string |  | Spécification de filtre logcat, par ex. `*:E` pour les erreurs uniquement, `MyTag:D *:S` pour un tag spécifique |
| serial | string |  | Numéro de série optionnel de l'appareil |
<!-- TOOL_PARAMETERS_END -->

## Exemples de filtres

| Filtre | Signification |
|--------|---------------|
| `*:E` | Uniquement le niveau erreur et au-dessus, quel que soit le tag |
| `MyTag:D *:S` | Debug de `MyTag`, silencer tout le reste |
| `ActivityManager:I *:S` | Info d'ActivityManager uniquement |

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "count": 100,
  "filter": "*:E"
}
```
<!-- TOOL_EXAMPLES_END -->
