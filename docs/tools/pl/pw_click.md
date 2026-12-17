# pw_click

Kliknij element w WebView używając selektora w stylu Playwright.

## Opis

Lokalizuje element za pomocą wstrzykniętego silnika automatyzacji Playwright, a następnie klika go. Obsługuje wszystkie typy selektorów Playwright, w tym CSS, XPath, tekstowe i oparte na rolach.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor w stylu Playwright (CSS, XPath, `text=`, `role=`, itp.) |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (użyj `ui_webview connect` lub najpierw dowolnego narzędzia `pw_*`)
- Użyj `timeout`, aby kontrolować, jak długo Playwright czeka na klikalność elementu
- Użyj `timeoutMs`, aby kontrolować, jak długo czekać na odpowiedź wstrzykniętego skryptu

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
