# pw_scroll

Ein Element (oder die Seite) um ein relatives Delta scrollen mittels `element.scrollBy()`.

## Beschreibung

Scrollt ein Element oder die Seite um einen relativen Pixel-Wert. Im Gegensatz zu `ui_swipe`, das native ADB-Touch-Gesten verwendet, nutzt dieses Tool JavaScript `scrollBy()` und funktioniert auch dann, wenn CSS `touch-action` oder `pointer-events` native Wischgesten blockieren. Wenn kein Selektor angegeben wird, wird das Scroll-Element des Dokuments (Seitenebene) gescrollt.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Optionale Seriennummer des Geräts |
| x | number |  | `0` | Horizontaler Scroll-Versatz (Standard 0) |
| y | number |  | `0` | Vertikaler Scroll-Versatz (Standard 0) |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Verwendet JavaScript `scrollBy()` statt nativer Touch-Gesten
- Funktioniert auch, wenn CSS `touch-action` oder `pointer-events` native Wischgesten blockieren

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 0,
  "y": 300
}
```
<!-- TOOL_EXAMPLES_END -->
