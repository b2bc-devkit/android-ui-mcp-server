# ui_record_actions

Start or stop recording UI interaction events on the device.

## Description

Starts a recording session that captures user-initiated UI interactions (taps, swipes, key presses, text input) from the device's event stream. The recording can then be replayed with `ui_play_actions`.

Physical interactions are captured via `getevent`, so events initiated by ADB tools during recording are also captured.

### Actions

| Action | Description |
|--------|-------------|
| `start` | Begin a new recording session |
| `stop` | End the active recording session and return the recorded actions |
| `status` | Check if a recording is currently active |

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
