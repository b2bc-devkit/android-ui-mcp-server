# pw_scroll_into_view

Scroll an element into the visible viewport using element.scrollIntoView().

## Description

Scrolls the matched element to the center of the viewport with smooth behavior. Useful for bringing off-screen elements into view before interacting with them. Uses the injected Playwright automation engine in the WebView.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | yes | — | CSS/Playwright selector of the element to scroll into view |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Scrolls the element to the center of the viewport with smooth behavior
- Useful before clicking or inspecting off-screen elements

## Examples

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": ".list-item:nth-child(42)", "timeoutMs": 10000 }
```
