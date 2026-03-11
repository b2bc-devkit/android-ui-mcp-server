<!-- TODO: translate to Português -->
# ui_clearText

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

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector (see formats above). For WebView mode, use a CSS selector. |
| webview | boolean | | If `true`, clear text in connected WebView DOM using CSS selector |
| serial | string | | Optional device serial |

## Examples

```json
{ "selector": "@id:com.example:id/emailInput" }
```

```json
{ "selector": "#email-input", "webview": true }
```
