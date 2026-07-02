# pw_scroll

Przewija element lub stronę o względne przesunięcie przy użyciu element.scrollBy().

## Opis

Wykorzystuje JavaScript `scrollBy()` do przewijania wewnątrz WebView. W przeciwieństwie do `ui_swipe`, które używa natywnych gestów dotykowych ADB, to narzędzie działa nawet wtedy, gdy CSS `touch-action` lub `pointer-events` blokują natywne gesty przesuwania przed dotarciem do zawartości WebView. Jeśli nie podano selektora, przewija element przewijania dokumentu (przewijanie na poziomie strony).

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Selektor CSS/Playwright przewijalnego elementu (opcjonalny — domyślnie strona) |
| deltaX | number | | 0 | Względne przesunięcie przewijania w poziomie w pikselach (dodatnie = w prawo) |
| deltaY | number | | 0 | Względne przesunięcie przewijania w pionie w pikselach (dodatnie = w dół) |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Działa nawet wtedy, gdy CSS `touch-action` lub `pointer-events` blokują natywne gesty dotykowe
- Używaj wartości dodatnich do przewijania w dół/w prawo, ujemnych do góry/w lewo
- Bez parametru `selector` przewija całą stronę

## Przykłady

```json
{ "deltaY": 300 }
```

```json
{ "selector": ".scroll-container", "deltaY": 500 }
```

```json
{ "deltaY": -200 }
```
