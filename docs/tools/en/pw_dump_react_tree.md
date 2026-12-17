# pw_dump_react_tree

Alias for React tree dump with optional rootSelector/maxDepth/includeProps. Returns a readable tree summary.

## Description

Dumps the React component tree as a readable text summary. Delegates to `pw_get_react_tree` and renders the result with optional props. Useful for understanding the component hierarchy of a React-based WebView without manually inspecting fibers.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string |  | CSS selector of the root element (optional — defaults to document body) |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Use `maxDepth` to limit traversal depth for large trees
- Use `includeProps` to surface specific prop values in the output

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
