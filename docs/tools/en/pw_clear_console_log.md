# pw_clear_console_log

Clear the captured console log buffer for the connected WebView.

## Description

Resets the in-memory console log buffer that accumulates entries from the connected WebView. After clearing, `pw_get_console_log` will only return entries logged after this call.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Examples

```json
{}
```
