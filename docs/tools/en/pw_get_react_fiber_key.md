# pw_get_react_fiber_key

Auto-discover the React internal fiber key prefix used in the current WebView.

## Description

React attaches internal properties like `__reactProps$<key>` and `__reactFiber$<key>` to DOM elements, where `<key>` is a random string that changes on every app rebuild/reinstall. This tool inspects the first child of `#root` (or `document.body`) and returns:
- `keys`: all React-internal property keys found on the element
- `fiberKeyPrefix`: the shared random suffix (e.g. `abc123def`) that can be used with `pw_eval`

One call replaces the manual `pw_eval` discovery pattern.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- The fiber key prefix changes on every app rebuild/reinstall — re-run after reinstalling the target app
- Use the returned `fiberKeyPrefix` with `pw_eval` to access React internals

## Examples

```json
{}
```

```json
{ "packageName": "com.example.app" }
```
