<!-- TODO: translate to Português -->
# pw_waitForSelector

Wait for an element matching a Playwright-style selector to appear in the WebView.

## Description

Uses the injected Playwright automation engine to poll until the specified element is in the desired state (`attached` or `visible`). Throws if the timeout is reached.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-style selector |
| timeout | number | | browser default | Playwright operation timeout in milliseconds |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds. Increase when WebView or page is slow to respond |
| state | string | | — | `attached` or `visible`. Defaults to Playwright's default (`visible`) |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- `attached` — element exists in DOM (may be hidden)
- `visible` — element is visible in the viewport

## Examples

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
