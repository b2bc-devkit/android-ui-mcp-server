# pw_dump_react_tree

Alias for React tree dump with optional rootSelector/maxDepth/includeProps. Returns a readable tree summary.

## Description

Dumps the React component tree as a readable text summary. Delegates to `pw_get_react_tree` and renders the result with optional props. Useful for understanding the component hierarchy of a React-based WebView without manually inspecting fibers.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| rootSelector | string | | — | Optional root selector (currently informational; traversal starts from detected React roots) |
| maxDepth | number | | 10 | Maximum depth to traverse |
| includeProps | string[] | | — | Optional list of prop names to include in textual output |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Use `maxDepth` to limit traversal depth for large trees
- Use `includeProps` to surface specific prop values in the output

## Examples

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 20, "includeProps": ["onClick", "disabled"] }
```
