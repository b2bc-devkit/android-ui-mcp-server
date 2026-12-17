# pw_wait_for_react_update

Wait for a React Fiber update to occur in the connected WebView.

## Description

Listens for React Fiber commit events via the injected automation engine. Resolves when a React state/props update cycle completes. Useful for synchronizing automation with async React state changes.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | CSS selector of the element to monitor |
| serial | string |  | — | Device serial number (optional — uses default device if omitted) |
| timeoutMs | number |  | `5000` | Maximum time to wait in milliseconds (default 5000) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- `timeoutMs` should always be larger than `timeout` to avoid CDP timeout before Playwright timeout
- Useful after triggering actions that cause async React state changes (e.g., button clicks, API calls)

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
