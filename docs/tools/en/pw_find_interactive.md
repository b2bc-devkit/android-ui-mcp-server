# pw_find_interactive

Find interactive elements with optional React handler metadata.

## Description

Queries all interactive elements (buttons, inputs, links, context-menu targets) in the WebView, extracts their CSS path, bounding rect, and React handler types, then filters by the requested category. Useful for discovering what can be clicked or focused in a WebView without manually inspecting the DOM.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| filter | string | | all | Filter interactive element type: `buttons`, `inputs`, `links`, `context-menu-targets`, or `all` |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Reports React handler metadata (e.g. `onClick`, `onMouseDown`) when available
- Use `filter` to narrow results to a specific element type

## Examples

```json
{ "filter": "buttons" }
```

```json
{ "filter": "all", "packageName": "com.example.app" }
```
