<!-- TODO: translate to Português -->
# ui_getElementBounds

Get the bounding box and center coordinates of a UI element.

## Description

Searches the UI hierarchy for an element matching the given criteria and returns its screen bounds (`left`, `top`, `right`, `bottom`) and center coordinates (`centerX`, `centerY`).

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| className | string | | Android class name, e.g. `android.widget.Button` |
| text | string | | Exact text match |
| resourceId | string | | Resource ID, e.g. `com.example:id/submit` |
| contentDesc | string | | Content description / accessibility label |
| packageName | string | | Package name filter |
| xpath | string | | Raw XPath, e.g. `//node[@text="OK"]` |
| serial | string | | Optional device serial |

At least one filter criterion must be provided.

## Examples

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
