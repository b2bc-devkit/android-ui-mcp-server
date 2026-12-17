# pw_find_interactive

Find interactive elements with optional React handler metadata.

## Description

Queries all interactive elements (buttons, inputs, links, context-menu targets) in the WebView, extracts their CSS path, bounding rect, and React handler types, then filters by the requested category. Useful for discovering what can be clicked or focused in a WebView without manually inspecting the DOM.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Reports React handler metadata (e.g. `onClick`, `onMouseDown`) when available
- Use `filter` to narrow results to a specific element type

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
