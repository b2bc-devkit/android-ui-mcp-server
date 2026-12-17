# ui_rotate

Rotate the device screen.

## Description

Sets the screen orientation to portrait, landscape, or auto-rotation mode.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| direction | string | ✓ | Target rotation direction. Allowed values: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
