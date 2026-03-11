<!-- TODO: translate to Português -->
# ui_highlightElement

Visually highlight a UI element on the device screen.

## Description

Draws a colored overlay or border on a UI element identified by XPath. Useful for screenshot debugging — take a screenshot after highlighting to visually confirm which element was targeted.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | XPath selector identifying the element to highlight |
| serial | string | | Optional device serial |

## Examples

```json
{ "selector": "//node[@text='Login']" }
```
