# adb_logcat

Afficher les journaux bruts de l'appareil Android connecté.

## Description

Récupère la sortie récente de logcat, éventuellement filtrée par niveau de journal, nom de package ou une spécification de filtre logcat. Lorsque `packageName` est fourni et que `strict` est `true`, seuls les journaux du PID de cette application sont renvoyés.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| lines | number | | 100 | Nombre de lignes de journal récentes à récupérer |
| filter | string | | — | Spécification de filtre logcat, par ex. `*:E` pour les erreurs uniquement, `MyTag:D *:S` pour un tag spécifique |
| packageName | string | | — | Filtrer les journaux pour un package d'application spécifique |
| strict | boolean | | false | Lorsque `true` et `packageName` est défini, filtrer exclusivement par le PID de l'application |
| serial | string | | — | Numéro de série optionnel de l'appareil |

## Exemples de filtres

| Filtre | Signification |
|--------|---------------|
| `*:E` | Uniquement le niveau erreur et au-dessus, quel que soit le tag |
| `MyTag:D *:S` | Debug de `MyTag`, silencer tout le reste |
| `ActivityManager:I *:S` | Info d'ActivityManager uniquement |

## Exemples

```json
{ "lines": 200, "filter": "*:E" }
```

```json
{
  "packageName": "com.example.app",
  "strict": true,
  "lines": 500
}
```
