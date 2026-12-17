# pw_click

Click on an element in a WebView using a Playwright-style selector.

## Description

Locates the element via the injected Playwright automation engine, then clicks it. Supports all Playwright selector types including CSS, XPath, text, and role selectors.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector of the element to click |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Use `timeout` to control how long Playwright waits for the element to be clickable
- Use `timeoutMs` to control how long to wait for the injected script to respond

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
