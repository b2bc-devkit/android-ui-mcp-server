# pw_scroll_into_view

Przewija element do widocznego obszaru widoku przy użyciu element.scrollIntoView().

## Opis

Przewija dopasowany element na środek obszaru widoku z płynnym zachowaniem. Przydatne do wprowadzenia elementów poza ekranem w widoczny obszar przed interakcją z nimi. Wykorzystuje wstrzyknięty silnik automatyzacji Playwright w WebView.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor CSS/Playwright elementu do przewinięcia w widok |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Przewija element na środek obszaru widoku z płynnym zachowaniem
- Przydatne przed klikaniem lub badaniem elementów poza ekranem

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
