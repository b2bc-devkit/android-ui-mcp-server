# pw_react_click

Click a React component by resolving its fiber tree and invoking the handler from memoizedProps directly.

## Description

Unlike `pw_click`, this tool ONLY uses the React fiber path — no DOM events are dispatched. This is the recommended approach for React 18+ apps where synthetic `MouseEvent` dispatch does not propagate through React's event delegation on the root container.

The tool walks up the fiber tree from the matched DOM element to find the nearest handler in `memoizedProps` and calls it with a synthetic event object.

Supports finding elements by CSS selector (`selector`) or by visible text content (`textContent`). Use `eventType` to trigger `onClick` (default), `onContextMenu`, or `onMouseDown`. Use `maxFiberDepth` to control how deep the fiber tree walk goes (default: 15).

Returns `success`, `foundAt` (fiber depth), `elementTag`, and `handlerName`.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS selector of the element to click |
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- No DOM events are dispatched — only the React handler is invoked directly
- Preferred over `pw_click` for React 18+ apps
- Use `textContent` when the target lacks a stable CSS selector

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
