<!-- TODO: translate to Português -->
# ui_inputText

Type text into the currently focused or selected input field.

## Description

Sends text input to the device. Can target a specific element by selector, or type into the currently focused field if no selector is given.

Supports native Android input and WebView DOM input. In WebView mode, sets the value attribute and dispatches input/change events.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| text | string | ✓ | Text to type |
| selector | string | | XPath selector (native) or CSS selector (WebView) to focus before typing |
| webview | boolean | | If `true`, type into WebView DOM element |
| serial | string | | Optional device serial |

## Examples

Type into focused field:
```json
{ "text": "hello@example.com" }
```

Target a specific element:
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

Type in WebView:
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
