# pw_select_react_component

Select a React component in the WebView using a react= selector.

## Description

Finds and selects a React component in the connected WebView using the Playwright `react=` selector syntax. Returns information about the component instance, its props, and DOM node. Useful as a first step before interacting with React-specific elements.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector of the element |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Component names are case-sensitive
- Prop filters (`[prop=value]`) are optional
- Use `pw_get_react_tree` first to discover component names

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
