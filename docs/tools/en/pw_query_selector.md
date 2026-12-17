# pw_query_selector

Find the first DOM element matching a Playwright-style selector in the WebView.

## Description

Uses the injected Playwright automation engine to locate the first element that matches the selector. Returns the element's properties, attributes, and bounding box.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector to query |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Examples

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
