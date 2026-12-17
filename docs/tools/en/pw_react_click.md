# pw_react_click

Click a React component by resolving its fiber tree and invoking the handler from memoizedProps directly.

## Description

Unlike `pw_click`, this tool ONLY uses the React fiber path — no DOM events are dispatched. This is the recommended approach for React 18+ apps where synthetic `MouseEvent` dispatch does not propagate through React's event delegation on the root container.

The tool walks up the fiber tree from the matched DOM element to find the nearest handler in `memoizedProps` and calls it with a synthetic event object.

Supports finding elements by CSS selector (`selector`) or by visible text content (`textContent`). Use `eventType` to trigger `onClick` (default), `onContextMenu`, or `onMouseDown`. Use `maxFiberDepth` to control how deep the fiber tree walk goes (default: 15).

Returns `success`, `foundAt` (fiber depth), `elementTag`, and `handlerName`.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | | — | CSS selector to find the target element. Either `selector` or `textContent` is required |
| textContent | string | | — | Find the most specific element whose textContent contains this string. Preferred over `selector` for React components that lack stable CSS classes |
| eventType | string | | click | Which React event handler to invoke: `click` (onClick), `contextmenu` (onContextMenu), or `mousedown` (onMouseDown) |
| maxFiberDepth | number | | 15 | How many levels up the React fiber tree to search for the handler |
| payload | object | | — | Additional synthetic event properties to merge (e.g. `{ clientX: 100, clientY: 200 }`) |
| timeout | number | | 30000 | Timeout in milliseconds to wait for element visibility when using `selector` |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- No DOM events are dispatched — only the React handler is invoked directly
- Preferred over `pw_click` for React 18+ apps
- Use `textContent` when the target lacks a stable CSS selector

## Examples

```json
{ "selector": "#submit" }
```

```json
{ "textContent": "Submit", "eventType": "click" }
```

```json
{ "textContent": "Menu", "eventType": "contextmenu" }
```
