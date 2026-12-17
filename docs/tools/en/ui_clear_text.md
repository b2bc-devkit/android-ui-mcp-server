# ui_clear_text

Clear text from an input field by selector (native UI or WebView DOM).

## Description

In **native mode**: resolves the field by selector, clicks it, selects all text, and deletes it. If the selector does not match, automatically tries to find the currently focused `EditText` as fallback.

In **WebView mode** (`webview: true`): clears text in the connected WebView DOM using a CSS selector.

### Selector Formats (Native Mode)

| Format | Example |
|--------|---------|
| Plain text (current field value) | `Hello World` |
| Resource ID | `@id:com.example:id/emailInput` |
| Class name | `@class:android.widget.EditText` |
| Content description | `@desc:Email address` |
| XPath | `//node[@text='...']` |

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
