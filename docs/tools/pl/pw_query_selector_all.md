# pw_query_selector_all

Znajdź wszystkie elementy DOM pasujące do selektora w stylu Playwright w WebView.

## Opis

Używa wstrzykniętego silnika automatyzacji Playwright do zlokalizowania wszystkich elementów pasujących do selektora. Zwraca listę elementów z ich właściwościami, atrybutami i ramkami ograniczającymi.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor w stylu Playwright (CSS, XPath, `text=`, `role=`, itp.) |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
