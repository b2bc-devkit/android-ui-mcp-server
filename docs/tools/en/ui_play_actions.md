# ui_play_actions

Play back a previously recorded sequence of UI actions.

## Description

Replays a list of UI actions (clicks, taps, swipes, text input, key presses, waits) on the device. Actions can be provided directly or loaded from a previously saved recording session.

Actions are replayed in order with their original timing (with an optional speed multiplier).

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| actions | array<object> | ✓ | Array of actions to execute sequentially |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Action Format

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "actions": [
    {
      "type": "click",
      "xpath": "//node[@text='Login']"
    }
  ]
}
```
<!-- TOOL_EXAMPLES_END -->
