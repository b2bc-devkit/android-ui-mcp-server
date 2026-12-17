# ui_wait_for_activity

Wait until a specific Android Activity becomes the foreground activity.

## Description

Polls the foreground activity at regular intervals until it matches the expected activity name or the timeout is reached. Useful for waiting after a navigation event before interacting with the new screen.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| activity | string | ✓ | Activity name (or substring) to wait for |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| timeoutMs | number |  | Timeout in milliseconds (default 10000) |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
