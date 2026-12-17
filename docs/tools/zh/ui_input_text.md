# ui_input_text

在当前聚焦或选中的输入框中输入文本。

## 描述

向设备发送文本输入。可以通过选择器定位特定元素，如果未提供选择器则在当前聚焦的输入框中输入。

支持原生 Android 输入和 WebView DOM 输入。在 WebView 模式下，会设置 value 属性并触发 input/change 事件。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| text | string | ✓ | 要输入的文本 |
| selector | string | | 输入前聚焦的 XPath 选择器（原生）或 CSS 选择器（WebView） |
| webview | boolean | | 如果为 `true`，则在 WebView DOM 元素中输入 |
| serial | string | | 可选设备序列号 |

## 示例

在聚焦的输入框中输入：
```json
{ "text": "hello@example.com" }
```

定位特定元素：
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

在 WebView 中输入：
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
