# pw_set_value

Set the value of an input element in the WebView using a Playwright-style selector.

## Description

Directly sets the `.value` property of an input element via the injected Playwright automation engine and dispatches appropriate events (`input`, `change`). Unlike `pw_fill`, this is lower-level and may bypass some framework-level event handlers.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector of the input element |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
| value | string | ✓ | Value to set |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Prefer `pw_fill` for React/Angular/Vue inputs to properly trigger framework change detection
- Use `pw_set_value` when direct property assignment is required

## Examples

```json
{ "selector": "input#quantity", "value": "5" }
```
