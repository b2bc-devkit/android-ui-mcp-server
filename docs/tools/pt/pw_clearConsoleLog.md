<!-- TODO: translate to Português -->
# pw_clearConsoleLog

Clear the captured console log buffer for the connected WebView.

## Description

Resets the in-memory console log buffer that accumulates entries from the connected WebView. After clearing, `pw_getConsoleLog` will only return entries logged after this call.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | Optional package name (reserved for future use) |

## Examples

```json
{}
```
