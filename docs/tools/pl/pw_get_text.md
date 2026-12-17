# pw_get_text

Pobierz treść tekstową elementu w WebView.

## Opis

Lokalizuje element za pomocą wstrzykniętego silnika automatyzacji Playwright i zwraca jego pełną treść tekstową (`element.textContent`), przyciętą z białych znaków na początku/końcu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor w stylu Playwright |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
