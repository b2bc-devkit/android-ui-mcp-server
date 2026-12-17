# pw_query_selector_all

Find all DOM elements matching a Playwright-style selector in the WebView.

## Description

Uses the injected Playwright automation engine to locate all elements that match the selector. Returns a list of elements with their properties, attributes, and bounding boxes.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector to query |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Examples

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
