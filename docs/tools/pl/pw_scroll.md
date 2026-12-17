# pw_scroll

Przewija element lub stronę o względne przesunięcie przy użyciu element.scrollBy().

## Opis

Wykorzystuje JavaScript `scrollBy()` do przewijania wewnątrz WebView. W przeciwieństwie do `ui_swipe`, które używa natywnych gestów dotykowych ADB, to narzędzie działa nawet wtedy, gdy CSS `touch-action` lub `pointer-events` blokują natywne gesty przesuwania przed dotarciem do zawartości WebView. Jeśli nie podano selektora, przewija element przewijania dokumentu (przewijanie na poziomie strony).

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Domyślnie | Opis |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Opcjonalny numer seryjny urządzenia |
| x | number |  | `0` | Poziome przesunięcie przewijania (domyślnie 0) |
| y | number |  | `0` | Pionowe przesunięcie przewijania (domyślnie 0) |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Działa nawet wtedy, gdy CSS `touch-action` lub `pointer-events` blokują natywne gesty dotykowe
- Używaj wartości dodatnich do przewijania w dół/w prawo, ujemnych do góry/w lewo
- Bez parametru `selector` przewija całą stronę

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 0,
  "y": 300
}
```
<!-- TOOL_EXAMPLES_END -->
