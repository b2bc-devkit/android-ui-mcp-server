# pw_wait_for_selector

Wait for an element matching a Playwright-style selector to appear in the WebView.

## Description

Uses the injected Playwright automation engine to poll until the specified element is in the desired state (`attached` or `visible`). Throws if the timeout is reached.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | CSS selector to wait for |
| serial | string |  | — | Device serial number (optional — uses default device if omitted) |
| timeoutMs | number |  | `5000` | Maximum time to wait in milliseconds (default 5000) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- `attached` — element exists in DOM (may be hidden)
- `visible` — element is visible in the viewport

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
