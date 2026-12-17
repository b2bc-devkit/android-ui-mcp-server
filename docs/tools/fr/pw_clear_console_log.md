# pw_clear_console_log

Effacer le tampon des journaux de console capturés pour le WebView connecté.

## Description

Réinitialise le tampon des journaux de console en mémoire qui accumule les entrées du WebView connecté. Après l'effacement, `pw_get_console_log` ne renverra que les entrées journalisées après cet appel.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

```json
{}
```
