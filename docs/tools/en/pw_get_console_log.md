# pw_get_console_log

Retrieve console log entries captured from the connected WebView.

## Description

Returns console log entries that have been captured from the connected WebView since the last connection or buffer clear. Entries include log level, message, timestamp, and source location when available.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Log capture begins when a WebView connection is established
- Use `pw_clear_console_log` to reset the buffer
- The buffer is cleared automatically on disconnect

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
