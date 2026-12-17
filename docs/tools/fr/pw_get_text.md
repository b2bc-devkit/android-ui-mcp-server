# pw_get_text

Obtenir le contenu textuel d'un élément dans le WebView.

## Description

Localise l'élément via le moteur d'automatisation Playwright injecté et renvoie son contenu textuel complet (`element.textContent`), débarrassé des espaces de début et de fin.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur de style Playwright |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
