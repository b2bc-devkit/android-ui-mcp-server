<!-- TODO: translate to Português -->
# ui_setClipboard

Set the Android clipboard content to a given text value.

## Description

Writes the given text to the device clipboard. The text can then be pasted by the user or by automation using Ctrl+V / `ui_pressKey paste`.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| text | string | ✓ | Text to write to the clipboard |
| serial | string | | Optional device serial when multiple devices are connected |

## Examples

```json
{ "text": "Hello from clipboard!" }
```
