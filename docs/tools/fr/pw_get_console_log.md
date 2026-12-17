# pw_get_console_log

Récupérer les entrées de journal de console capturées depuis le WebView connecté.

## Description

Renvoie les entrées de journal de console capturées depuis le WebView connecté depuis la dernière connexion ou le dernier effacement du tampon. Les entrées incluent le niveau de journal, le message, l'horodatage et l'emplacement source lorsque disponible.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| limit | number | | 100 | Nombre maximum d'entrées à renvoyer (les plus récentes) |
| level | string | | — | Filtrer par niveau de journal (`log`, `info`, `warn`, `error`, `debug`). Renvoie tous les niveaux si omis |
| packageName | string | | — | Nom de package optionnel (réservé pour un usage futur) |

## Notes

- La capture des journaux commence lorsqu'une connexion WebView est établie
- Utilisez `pw_clear_console_log` pour réinitialiser le tampon
- Le tampon est effacé automatiquement lors de la déconnexion

## Exemples

```json
{ "limit": 50 }
```

```json
{ "level": "error", "limit": 20 }
```
