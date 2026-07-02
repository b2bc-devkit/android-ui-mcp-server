# pw_fill

Wypełnij element wejściowy wartością używając selektora w stylu Playwright.

## Opis

Lokalizuje element input/textarea w połączonym WebView za pomocą wstrzykniętego silnika automatyzacji Playwright, czyści go i wpisuje określoną wartość.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| selector | string | ✓ | — | Selektor w stylu Playwright celujący w element wejściowy |
| value | string | ✓ | — | Wartość do wypełnienia |
| timeout | number | | domyślny przeglądarki | Limit czasu operacji Playwright w milisekundach |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach. Zwiększ, gdy WebView lub strona wolno odpowiada |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Uwagi

- Czyści istniejącą wartość przed wypełnieniem
- Użyj `pw_press` z `Enter` po wypełnieniu, aby wysłać formularze

## Przykłady

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
