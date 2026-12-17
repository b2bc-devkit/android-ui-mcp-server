# pw_click

Cliquer sur un élément dans un WebView avec un sélecteur de style Playwright.

## Description

Localise l'élément via le moteur d'automatisation Playwright injecté, puis clique dessus. Prend en charge tous les types de sélecteurs Playwright, y compris CSS, XPath, texte et sélecteurs de rôle.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur de style Playwright (CSS, XPath, `text=`, `role=`, etc.) |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez `ui_webview connect` ou n'importe quel outil `pw_*` d'abord)
- Utilisez `timeout` pour contrôler le temps d'attente de Playwright pour que l'élément soit cliquable
- Utilisez `timeoutMs` pour contrôler le temps d'attente de la réponse du script injecté

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
