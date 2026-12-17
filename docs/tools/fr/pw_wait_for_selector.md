# pw_wait_for_selector

Attendre qu'un élément correspondant à un sélecteur de style Playwright apparaisse dans le WebView.

## Description

Utilise le moteur d'automatisation Playwright injecté pour interroger jusqu'à ce que l'élément spécifié soit dans l'état souhaité (`attached` ou `visible`). Lève une exception si le délai d'attente est atteint.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Sélecteur de style Playwright |
| serial | string |  | — | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| timeoutMs | number |  | `5000` | Délai d'attente RPC CDP en millisecondes. Augmentez lorsque le WebView ou la page est lent à répondre |
<!-- TOOL_PARAMETERS_END -->

## Notes

- `attached` — l'élément existe dans le DOM (peut être caché)
- `visible` — l'élément est visible dans la fenêtre d'affichage

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
