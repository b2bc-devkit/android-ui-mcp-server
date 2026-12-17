# ui_find_elements

Find all UI elements matching given criteria in the current view hierarchy.

## Description

Searches the UIAutomator2 UI hierarchy (or WebView DOM) for elements matching one or more criteria. Supports XPath, class name, text, resource ID, content description, package name, and clickability filters.

When `webview: true`, queries the connected WebView DOM using a CSS selector.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| xpath | string | ✓ | XPath-like selector to match elements |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
