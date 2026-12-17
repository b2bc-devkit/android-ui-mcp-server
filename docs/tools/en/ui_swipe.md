# ui_swipe

Perform a swipe gesture on the Android device screen.

## Description

Simulates a swipe from one coordinate to another. Can be used for scrolling, swiping cards, dismissing notifications, and other gesture-based interactions.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| durationMs | number |  | Swipe duration in milliseconds (default 300) |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| x1 | number | ✓ | Start x coordinate |
| x2 | number | ✓ | End x coordinate |
| y1 | number | ✓ | Start y coordinate |
| y2 | number | ✓ | End y coordinate |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x1": 540,
  "y1": 1400,
  "x2": 540,
  "y2": 400
}
```
<!-- TOOL_EXAMPLES_END -->
