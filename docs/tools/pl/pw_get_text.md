# pw_get_text

Pobierz treść tekstową elementu w WebView.

## Opis

Lokalizuje element za pomocą wstrzykniętego silnika automatyzacji Playwright i zwraca jego pełną treść tekstową (`element.textContent`), przyciętą z białych znaków na początku/końcu.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| selector | string | ✓ | — | Selektor w stylu Playwright |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Przykłady

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
