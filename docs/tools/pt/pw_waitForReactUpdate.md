<!-- TODO: translate to Português -->
# pw_waitForReactUpdate

Wait for a React Fiber update to occur in the connected WebView.

## Description

Listens for React Fiber commit events via the injected automation engine. Resolves when a React state/props update cycle completes. Useful for synchronizing automation with async React state changes.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| timeout | number | | — | Maximum time in milliseconds to wait for a React Fiber update (Playwright-side) |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds. Should be greater than `timeout` |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- `timeoutMs` should always be larger than `timeout` to avoid CDP timeout before Playwright timeout
- Useful after triggering actions that cause async React state changes (e.g., button clicks, API calls)

## Examples

```json
{ "timeout": 5000, "timeoutMs": 10000 }
```
