# pw_get_text

Get the text content of an element in the WebView.

## Description

Locates the element via the injected Playwright automation engine and returns its full text content (`element.textContent`), trimmed of leading/trailing whitespace.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector of the element |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Examples

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
