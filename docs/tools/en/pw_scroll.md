# pw_scroll

Scroll an element or the page by a relative delta using element.scrollBy().

## Description

Uses JavaScript `scrollBy()` to scroll inside a WebView. Unlike `ui_swipe` which uses native ADB touch gestures, this tool works even when CSS `touch-action` or `pointer-events` block native swipe gestures from reaching the WebView content. If no selector is provided, scrolls the document scrolling element (page-level scroll).

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | | — | CSS/Playwright selector of the scrollable element (optional — defaults to page) |
| deltaX | number | | 0 | Horizontal scroll delta in pixels (positive = right) |
| deltaY | number | | 0 | Vertical scroll delta in pixels (positive = down) |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Works even when CSS `touch-action` or `pointer-events` block native touch gestures
- Use positive values to scroll down/right, negative for up/left
- Without `selector`, scrolls the entire page

## Examples

```json
{ "deltaY": 300 }
```

```json
{ "selector": ".scroll-container", "deltaY": 500 }
```

```json
{ "deltaY": -200 }
```
