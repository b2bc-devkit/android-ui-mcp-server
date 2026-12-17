# pw_scroll_into_view

Przewija element do widocznego obszaru widoku przy użyciu element.scrollIntoView().

## Opis

Przewija dopasowany element na środek obszaru widoku z płynnym zachowaniem. Przydatne do wprowadzenia elementów poza ekranem w widoczny obszar przed interakcją z nimi. Wykorzystuje wstrzyknięty silnik automatyzacji Playwright w WebView.

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| selector | string | yes | — | Selektor CSS/Playwright elementu do przewinięcia w widok |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Przewija element na środek obszaru widoku z płynnym zachowaniem
- Przydatne przed klikaniem lub badaniem elementów poza ekranem

## Przykłady

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": ".list-item:nth-child(42)", "timeoutMs": 10000 }
```
