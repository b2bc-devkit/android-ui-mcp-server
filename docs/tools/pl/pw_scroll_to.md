# pw_scroll_to

Przewija element (lub stronę) do bezwzględnej pozycji przy użyciu element.scrollTo().

## Opis

Ustawia pozycję przewijania na dokładne współrzędne x/y. Jeśli nie podano selektora, przewija element przewijania dokumentu (przewijanie na poziomie strony). Wykorzystuje wstrzyknięty silnik automatyzacji Playwright w WebView.

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Selektor CSS/Playwright przewijalnego elementu (opcjonalny — domyślnie strona) |
| x | number | | 0 | Bezwzględna pozycja przewijania w poziomie w pikselach |
| y | number | | 0 | Bezwzględna pozycja przewijania w pionie w pikselach |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Ustawia bezwzględną pozycję (w przeciwieństwie do `pw_scroll`, które używa względnego przesunięcia)
- Użyj `x: 0, y: 0`, aby przewinąć z powrotem na górę

## Przykłady

```json
{ "x": 0, "y": 0 }
```

```json
{ "selector": ".scroll-container", "x": 0, "y": 500 }
```
