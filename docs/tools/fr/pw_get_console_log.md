# pw_get_console_log

Récupérer les entrées de journal de console capturées depuis le WebView connecté.

## Description

Renvoie les entrées de journal de console capturées depuis le WebView connecté depuis la dernière connexion ou le dernier effacement du tampon. Les entrées incluent le niveau de journal, le message, l'horodatage et l'emplacement source lorsque disponible.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- La capture des journaux commence lorsqu'une connexion WebView est établie
- Utilisez `pw_clear_console_log` pour réinitialiser le tampon
- Le tampon est effacé automatiquement lors de la déconnexion

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
