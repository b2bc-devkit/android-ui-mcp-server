# ui_input_text

在当前聚焦或选中的输入框中输入文本。

## 描述

向设备发送文本输入。可以通过选择器定位特定元素，如果未提供选择器则在当前聚焦的输入框中输入。

支持原生 Android 输入和 WebView DOM 输入。在 WebView 模式下，会设置 value 属性并触发 input/change 事件。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| text | string | ✓ | 要输入的文本 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
