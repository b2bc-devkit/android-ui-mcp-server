# pw_scroll

Scroll an element or the page by a relative delta using element.scrollBy().

## Description

Uses JavaScript `scrollBy()` to scroll inside a WebView. Unlike `ui_swipe` which uses native ADB touch gestures, this tool works even when CSS `touch-action` or `pointer-events` block native swipe gestures from reaching the WebView content. If no selector is provided, scrolls the document scrolling element (page-level scroll).

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Device serial number (optional — uses default device if omitted) |
| x | number |  | `0` | Horizontal scroll offset (default 0) |
| y | number |  | `0` | Vertical scroll offset (default 0) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Works even when CSS `touch-action` or `pointer-events` block native touch gestures
- Use positive values to scroll down/right, negative for up/left
- Without `selector`, scrolls the entire page

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 0,
  "y": 300
}
```
<!-- TOOL_EXAMPLES_END -->
