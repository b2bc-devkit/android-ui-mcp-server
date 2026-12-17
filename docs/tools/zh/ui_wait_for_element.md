# ui_wait_for_element

等待 UI 元素在屏幕上出现。

## 描述

轮询直到指定元素变为可见或达到超时时间。同时支持原生 UIAutomator 模式和 WebView DOM 模式。适用于在导航、内容加载或异步状态变更后等待。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| timeoutMs | number |  | 最大等待时间，以毫秒为单位 |
| xpath | string | ✓ | 原生：XPath（`//...`）、`@id:`、`@desc:`、`@class:`、`@text:` 或纯文本。当 `webview: true` 时使用 CSS 选择器 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 在 WebView 模式下，必须先调用 `ui_webview connect`
- 成功时返回元素信息（边界、属性）
- 如果超时仍未找到元素，则返回错误

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
