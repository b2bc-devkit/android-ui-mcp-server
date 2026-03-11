<!-- TODO: translate to Português -->
# ui_waitForActivity

Wait until a specific Android Activity becomes the foreground activity.

## Description

Polls the foreground activity at regular intervals until it matches the expected activity name or the timeout is reached. Useful for waiting after a navigation event before interacting with the new screen.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| activity | string | ✓ | — | Activity name to wait for, e.g. `com.example.app/.MainActivity` or just `.MainActivity` |
| timeout | number | | 10000 | Maximum wait time in milliseconds |
| interval | number | | 500 | Polling interval in milliseconds |
| serial | string | | — | Optional device serial |

## Examples

```json
{
  "activity": "com.example.app/.DashboardActivity",
  "timeout": 15000
}
```
