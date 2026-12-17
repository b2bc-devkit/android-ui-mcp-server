# pw_wait_for_text_change

Wait until element text matches contains/notContains conditions.

## Description

Polls an element's text content in a WebView at configurable intervals until a condition is met: either until the text contains a specific string (`containsText`) or until the text no longer contains a specific string (`notContainsText`). Both conditions can be combined. Polling continues until the timeout expires.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| originalText | string | ✓ | — | The original text content to compare against |
| selector | string | ✓ | — | CSS selector of the element to monitor |
| serial | string |  | — | Device serial number (optional — uses default device if omitted) |
| timeoutMs | number |  | `5000` | Maximum time to wait in milliseconds (default 5000) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- At least one of `containsText` or `notContainsText` should be provided
- Both conditions can be combined — polling stops when both are satisfied
- Returns `matched: false` (with `success: true`) if the timeout expires without a match

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button",
  "originalText": "Loading"
}
```
<!-- TOOL_EXAMPLES_END -->
