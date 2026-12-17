# pw_get_react_tree

Get the React component tree from the connected WebView.

## Description

Traverses the React Fiber tree via the injected Playwright automation engine and returns a JSON representation of the component hierarchy. Useful for inspecting React component structure, props, and state in hybrid or React-based Android apps.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector of the element to inspect |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires the app to be using React in the WebView
- Large trees may take longer to serialize — increase `timeoutMs` accordingly
- Use `pw_select_react_component` to then interact with a specific component

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
