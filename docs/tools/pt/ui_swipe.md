<!-- TODO: translate to Português -->
# ui_swipe

Perform a swipe gesture on the Android device screen.

## Description

Simulates a swipe from one coordinate to another. Can be used for scrolling, swiping cards, dismissing notifications, and other gesture-based interactions.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| startX | number | ✓ | Starting X coordinate in pixels |
| startY | number | ✓ | Starting Y coordinate in pixels |
| endX | number | ✓ | Ending X coordinate in pixels |
| endY | number | ✓ | Ending Y coordinate in pixels |
| duration | number | | Swipe duration in milliseconds (default: 300) |
| serial | string | | Optional device serial |

## Examples

Swipe up (scroll down):
```json
{ "startX": 540, "startY": 1400, "endX": 540, "endY": 400 }
```

Swipe right (go back):
```json
{ "startX": 50, "startY": 960, "endX": 900, "endY": 960, "duration": 200 }
```
