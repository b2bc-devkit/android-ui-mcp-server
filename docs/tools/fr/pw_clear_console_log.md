# pw_clear_console_log

Effacer le tampon des journaux de console capturés pour le WebView connecté.

## Description

Réinitialise le tampon des journaux de console en mémoire qui accumule les entrées du WebView connecté. Après l'effacement, `pw_get_console_log` ne renverra que les entrées journalisées après cet appel.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| packageName | string | | — | Nom de package optionnel (réservé pour un usage futur) |

## Exemples

```json
{}
```
