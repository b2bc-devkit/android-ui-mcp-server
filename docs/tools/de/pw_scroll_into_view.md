# pw_scroll_into_view

Ein Element in den sichtbaren Viewport scrollen mittels `element.scrollIntoView()`.

## Beschreibung

Scrollt ein Element in die Mitte des sichtbaren Viewports mit sanftem Scrollverhalten. Nützlich, um Elemente, die sich außerhalb des sichtbaren Bereichs befinden, vor der Interaktion in den Sichtbereich zu bringen.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | CSS/Playwright-Selektor des Elements, das in den Viewport gescrollt werden soll |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Das Element wird in die Mitte des Viewports gescrollt
- Verwendet sanftes Scrollverhalten (`smooth`)

## Beispiele

```json
{ "selector": "#footer" }
```

```json
{ "selector": ".card-item", "timeoutMs": 60000 }
```
