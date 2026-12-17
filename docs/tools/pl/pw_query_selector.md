# pw_query_selector

Znajdź pierwszy element DOM pasujący do selektora w stylu Playwright w WebView.

## Opis

Używa wstrzykniętego silnika automatyzacji Playwright do zlokalizowania pierwszego elementu pasującego do selektora. Zwraca właściwości elementu, atrybuty i ramkę ograniczającą.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| selector | string | ✓ | — | Selektor w stylu Playwright (CSS, XPath, `text=`, `role=`, itp.) |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Przykłady

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
