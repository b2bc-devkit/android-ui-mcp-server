<!-- TODO: translate to Português -->
# pw_eval

Evaluate a JavaScript expression in the connected WebView context.

## Description

Executes JavaScript inside the WebView via the injected Playwright automation engine. Single-expression values are passed as-is. Multi-statement code or code containing variable declarations (`var`/`let`/`const`) or `return` statements is automatically wrapped in an IIFE (`(function(){...})()`), unless the expression already starts with one.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | JavaScript expression to evaluate |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds. Increase for scripts that produce results slowly |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Return value is serialized to JSON
- Use `pw_injectScript` for more complex scripts that need `await` at top level
- IIFE auto-wrapping handles most multi-statement cases automatically

## Examples

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
