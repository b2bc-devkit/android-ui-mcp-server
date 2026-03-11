<!-- TODO: translate to Português -->
# ui_scrollTo

Scroll the screen or a scrollable container to bring an element into view.

## Description

Scrolls in the specified direction until the target element is visible, or scrolls to a specific element identified by a selector. Supports native UI scrollable containers.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | | XPath selector of the target element to scroll to |
| direction | string | | Scroll direction: `up`, `down`, `left`, `right` |
| scrollSteps | number | | Number of scroll steps (default: 5) |
| containerSelector | string | | XPath of the scrollable container (defaults to first scrollable view) |
| serial | string | | Optional device serial |

## Examples

Scroll down until element is visible:
```json
{ "selector": "//node[@text='Footer']", "direction": "down" }
```

Scroll left in a horizontal list:
```json
{ "direction": "left", "scrollSteps": 3 }
```
