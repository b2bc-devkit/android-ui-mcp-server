# pw_scroll_to

Scroll an element (or the page) to an absolute position using element.scrollTo().

## Description

Sets the scroll position to exact x/y coordinates. If no selector is provided, scrolls the document scrolling element (page-level scroll). Uses the injected Playwright automation engine in the WebView.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | | — | CSS/Playwright selector of the scrollable element (optional — defaults to page) |
| x | number | | 0 | Absolute horizontal scroll position in pixels |
| y | number | | 0 | Absolute vertical scroll position in pixels |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Sets an absolute position (unlike `pw_scroll` which uses a relative delta)
- Use `x: 0, y: 0` to scroll back to the top

## Examples

```json
{ "x": 0, "y": 0 }
```

```json
{ "selector": ".scroll-container", "x": 0, "y": 500 }
```
