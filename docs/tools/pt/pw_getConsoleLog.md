<!-- TODO: translate to Português -->
# pw_getConsoleLog

Retrieve console log entries captured from the connected WebView.

## Description

Returns console log entries that have been captured from the connected WebView since the last connection or buffer clear. Entries include log level, message, timestamp, and source location when available.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| limit | number | | 100 | Maximum number of entries to return (most recent) |
| level | string | | — | Filter by log level (`log`, `info`, `warn`, `error`, `debug`). Returns all levels if omitted |
| packageName | string | | — | Optional package name (reserved for future use) |

## Notes

- Log capture begins when a WebView connection is established
- Use `pw_clearConsoleLog` to reset the buffer
- The buffer is cleared automatically on disconnect

## Examples

```json
{ "limit": 50 }
```

```json
{ "level": "error", "limit": 20 }
```
