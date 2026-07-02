# pw_scroll

Ein Element (oder die Seite) um ein relatives Delta scrollen mittels `element.scrollBy()`.

## Beschreibung

Scrollt ein Element oder die Seite um einen relativen Pixel-Wert. Im Gegensatz zu `ui_swipe`, das native ADB-Touch-Gesten verwendet, nutzt dieses Tool JavaScript `scrollBy()` und funktioniert auch dann, wenn CSS `touch-action` oder `pointer-events` native Wischgesten blockieren. Wenn kein Selektor angegeben wird, wird das Scroll-Element des Dokuments (Seitenebene) gescrollt.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | | — | CSS/Playwright-Selektor des scrollbaren Elements (optional — Standard: Seite) |
| deltaX | number | | 0 | Horizontaler Scroll-Delta in Pixeln (positiv = rechts) |
| deltaY | number | | 0 | Vertikaler Scroll-Delta in Pixeln (positiv = nach unten) |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Verwendet JavaScript `scrollBy()` statt nativer Touch-Gesten
- Funktioniert auch, wenn CSS `touch-action` oder `pointer-events` native Wischgesten blockieren

## Beispiele

```json
{ "deltaY": 300 }
```

```json
{ "selector": ".scroll-container", "deltaY": 500 }
```

```json
{ "deltaY": -200 }
```
