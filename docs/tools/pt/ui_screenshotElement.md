<!-- TODO: translate to Português -->
# ui_screenshotElement

Take a screenshot of a specific UI element.

## Description

Captures only the area of the screen occupied by the UI element identified by the given XPath selector. Returns a base64-encoded PNG of the cropped element region.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | XPath selector to identify the element |
| serial | string | | Optional device serial |

## Examples

```json
{ "selector": "//node[@resource-id='com.example:id/profileImage']" }
```

```json
{ "selector": "//node[@text='Submit']" }
```
