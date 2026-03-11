<!-- TODO: translate to Português -->
# pw_selectReactComponent

Select a React component in the WebView using a react= selector.

## Description

Finds and selects a React component in the connected WebView using the Playwright `react=` selector syntax. Returns information about the component instance, its props, and DOM node. Useful as a first step before interacting with React-specific elements.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| query | string | ✓ | — | React selector query in the format `react=ComponentName[prop=value]` |
| timeoutMs | number | | 30000 | CDP RPC timeout in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Component names are case-sensitive
- Prop filters (`[prop=value]`) are optional
- Use `pw_getReactTree` first to discover component names

## Examples

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
