# pw_scroll_into_view

Scroll an element into the visible viewport using element.scrollIntoView().

## Description

Scrolls the matched element to the center of the viewport with smooth behavior. Useful for bringing off-screen elements into view before interacting with them. Uses the injected Playwright automation engine in the WebView.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector of the element to scroll into view |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Scrolls the element to the center of the viewport with smooth behavior
- Useful before clicking or inspecting off-screen elements

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
