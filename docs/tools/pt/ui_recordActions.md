<!-- TODO: translate to Português -->
# ui_recordActions

Start or stop recording UI interaction events on the device.

## Description

Starts a recording session that captures user-initiated UI interactions (taps, swipes, key presses, text input) from the device's event stream. The recording can then be replayed with `ui_playActions`.

Physical interactions are captured via `getevent`, so events initiated by ADB tools during recording are also captured.

### Actions

| Action | Description |
|--------|-------------|
| `start` | Begin a new recording session |
| `stop` | End the active recording session and return the recorded actions |
| `status` | Check if a recording is currently active |

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | `start`, `stop`, or `status` |
| serial | string | | Optional device serial |

## Examples

Start recording:
```json
{ "action": "start" }
```

Stop and retrieve actions:
```json
{ "action": "stop" }
```
