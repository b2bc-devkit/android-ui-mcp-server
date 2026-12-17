# pw_fill

Remplir un élément de saisie avec une valeur en utilisant un sélecteur de style Playwright.

## Description

Localise un élément input/textarea dans le WebView connecté via le moteur d'automatisation Playwright injecté, l'efface, et saisit la valeur spécifiée.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur de style Playwright ciblant l'élément de saisie |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| value | string | ✓ | Valeur à remplir dans le champ |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Efface la valeur existante avant de remplir
- Utilisez `pw_press` avec `Enter` après le remplissage pour soumettre les formulaires

## Exemples

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
