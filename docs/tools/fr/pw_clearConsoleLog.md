# pw_clearConsoleLog

Effacer le tampon des journaux de console capturés pour le WebView connecté.

## Description

Réinitialise le tampon des journaux de console en mémoire qui accumule les entrées du WebView connecté. Après l'effacement, `pw_getConsoleLog` ne renverra que les entrées journalisées après cet appel.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| packageName | string | | — | Nom de package optionnel (réservé pour un usage futur) |

## Exemples

```json
{}
```
