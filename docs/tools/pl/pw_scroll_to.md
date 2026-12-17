# pw_scroll_to

Przewija element (lub stronę) do bezwzględnej pozycji przy użyciu element.scrollTo().

## Opis

Ustawia pozycję przewijania na dokładne współrzędne x/y. Jeśli nie podano selektora, przewija element przewijania dokumentu (przewijanie na poziomie strony). Wykorzystuje wstrzyknięty silnik automatyzacji Playwright w WebView.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| x | number | ✓ | Bezwzględna pozycja przewijania w poziomie w pikselach |
| y | number | ✓ | Bezwzględna pozycja przewijania w pionie w pikselach |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Ustawia bezwzględną pozycję (w przeciwieństwie do `pw_scroll`, które używa względnego przesunięcia)
- Użyj `x: 0, y: 0`, aby przewinąć z powrotem na górę

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 100,
  "y": 200
}
```
<!-- TOOL_EXAMPLES_END -->
