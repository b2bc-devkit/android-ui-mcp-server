<!-- TODO: translate to Português -->
# pw_getReactTree

Get the React component tree from the connected WebView.

## Description

Traverses the React Fiber tree via the injected Playwright automation engine and returns a JSON representation of the component hierarchy. Useful for inspecting React component structure, props, and state in hybrid or React-based Android apps.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| maxDepth | number | | — | Maximum component tree depth to traverse |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds. Increase for large trees or slow WebViews |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires the app to be using React in the WebView
- Large trees may take longer to serialize — increase `timeoutMs` accordingly
- Use `pw_selectReactComponent` to then interact with a specific component

## Examples

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 10, "timeoutMs": 60000 }
```
