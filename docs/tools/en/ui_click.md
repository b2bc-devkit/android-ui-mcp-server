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

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| x | number |  | Absolute x coordinate to tap |
| xpath | string |  | XPath-like selector of the element to click |
| y | number |  | Absolute y coordinate to tap |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
