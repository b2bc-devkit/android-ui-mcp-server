# pw_fill

Fill an input element with a value using a Playwright-style selector.

## Description

Locates an input/textarea element in the connected WebView via the injected Playwright automation engine, clears it, and types the specified value.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector of the input element |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
| value | string | ✓ | Value to fill into the input field |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Clears the existing value before filling
- Use `pw_press` with `Enter` after filling to submit forms

## Examples

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
