# pw_wait_for_network_idle

Wait until the WebView has no pending XHR or fetch requests.

## Description

Monitors active network requests from the connected WebView and resolves once there have been no pending XHR or fetch requests for the specified idle time. Useful for waiting after page navigation or actions that trigger network activity.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Device serial number (optional — uses default device if omitted) |
| timeoutMs | number |  | `5000` | Maximum time to wait in milliseconds (default 5000) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Only monitors XHR and fetch — does not track WebSockets or other protocols
- Use after navigation or button presses that trigger API calls
- Increase `timeout` for slow network conditions

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
