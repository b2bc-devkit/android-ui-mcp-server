# pw_scroll_to

Scroll an element (or the page) to an absolute position using element.scrollTo().

## Description

Sets the scroll position to exact x/y coordinates. If no selector is provided, scrolls the document scrolling element (page-level scroll). Uses the injected Playwright automation engine in the WebView.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Device serial number (optional — uses default device if omitted) |
| x | number | ✓ | Absolute horizontal scroll position |
| y | number | ✓ | Absolute vertical scroll position |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Sets an absolute position (unlike `pw_scroll` which uses a relative delta)
- Use `x: 0, y: 0` to scroll back to the top

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 100,
  "y": 200
}
```
<!-- TOOL_EXAMPLES_END -->
