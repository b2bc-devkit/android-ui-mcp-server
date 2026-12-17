# pw_fill

Wypełnij element wejściowy wartością używając selektora w stylu Playwright.

## Opis

Lokalizuje element input/textarea w połączonym WebView za pomocą wstrzykniętego silnika automatyzacji Playwright, czyści go i wpisuje określoną wartość.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor w stylu Playwright celujący w element wejściowy |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| value | string | ✓ | Wartość do wypełnienia |
<!-- TOOL_PARAMETERS_END -->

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
