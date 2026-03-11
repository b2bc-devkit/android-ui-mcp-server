<!-- TODO: translate to Português -->
# pw_waitForNetworkIdle

Wait until the WebView has no pending XHR or fetch requests.

## Description

Monitors active network requests from the connected WebView and resolves once there have been no pending XHR or fetch requests for the specified idle time. Useful for waiting after page navigation or actions that trigger network activity.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| timeout | number | | 10000 | Maximum time to wait in milliseconds |
| idleTime | number | | 500 | Minimum duration with no pending requests to consider the network idle (ms) |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Only monitors XHR and fetch — does not track WebSockets or other protocols
- Use after navigation or button presses that trigger API calls
- Increase `timeout` for slow network conditions

## Examples

```json
{}
```

```json
{ "timeout": 15000, "idleTime": 1000 }
```
