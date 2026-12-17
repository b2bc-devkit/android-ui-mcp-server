# pw_query_selector_all

Znajdź wszystkie elementy DOM pasujące do selektora w stylu Playwright w WebView.

## Opis

Używa wstrzykniętego silnika automatyzacji Playwright do zlokalizowania wszystkich elementów pasujących do selektora. Zwraca listę elementów z ich właściwościami, atrybutami i ramkami ograniczającymi.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| selector | string | ✓ | — | Selektor w stylu Playwright (CSS, XPath, `text=`, `role=`, itp.) |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Przykłady

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
