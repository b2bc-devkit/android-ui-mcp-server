# ui_wait_for_element

Wait for a UI element to appear on the screen.

## Description

Polls until the specified element becomes visible or the timeout is reached. Works in both native UIAutomator mode and WebView DOM mode. Useful for waiting after navigation, content loading, or async state changes.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| timeoutMs | number |  | Timeout in milliseconds (default 10000) |
| xpath | string | ✓ | XPath-like selector of the element to wait for |
<!-- TOOL_PARAMETERS_END -->

## Notes

- In WebView mode, `ui_webview connect` must be called first
- Returns element info (bounds, attributes) on success
- Returns an error if the timeout is reached without finding the element

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
