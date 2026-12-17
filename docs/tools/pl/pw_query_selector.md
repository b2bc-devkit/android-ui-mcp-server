# pw_query_selector

Znajdź pierwszy element DOM pasujący do selektora w stylu Playwright w WebView.

## Opis

Używa wstrzykniętego silnika automatyzacji Playwright do zlokalizowania pierwszego elementu pasującego do selektora. Zwraca właściwości elementu, atrybuty i ramkę ograniczającą.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor w stylu Playwright (CSS, XPath, `text=`, `role=`, itp.) |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
