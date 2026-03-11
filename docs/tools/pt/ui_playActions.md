<!-- TODO: translate to Português -->
# ui_playActions

Play back a previously recorded sequence of UI actions.

## Description

Replays a list of UI actions (clicks, taps, swipes, text input, key presses, waits) on the device. Actions can be provided directly or loaded from a previously saved recording session.

Actions are replayed in order with their original timing (with an optional speed multiplier).

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| actions | array | (or sessionId) | Array of action objects to replay |
| sessionId | string | (or actions) | ID of a previously recorded session to replay |
| speedMultiplier | number | | Replay speed factor (e.g., `2` = 2× faster, `0.5` = half speed) |
| serial | string | | Optional device serial |

## Action Format

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Examples

```json
{
  "sessionId": "session-abc123",
  "speedMultiplier": 1.5
}
```
