<!-- TODO: translate to Português -->
# ui_click

Click on a UI element on the Android device.

## Description

Clicks a UI element identified by an XPath selector, or taps at specific screen coordinates. XPath selectors are evaluated against the live UIAutomator2 UI hierarchy dump.

### Common XPath Patterns

| Pattern | Example |
|---------|---------|
| By text | `//node[@text='Button Text']` |
| By resource ID | `//node[@resource-id='com.example:id/submit']` |
| By class | `//node[@class='android.widget.Button']` |
| By content-desc | `//node[@content-desc='Menu']` |
| Combined | `//node[@class='android.widget.Button' and @text='OK']` |
| Contains text | `//node[contains(@text, 'Hello')]` |

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | (or x/y) | XPath selector to find the element |
| x | number | (or selector) | X coordinate for direct tap |
| y | number | (or selector) | Y coordinate for direct tap |
| serial | string | | Optional device serial |

## Examples

```json
{ "selector": "//node[@text='Login']" }
```

```json
{ "x": 540, "y": 960 }
```
