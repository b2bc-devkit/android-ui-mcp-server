# ui_click_by_text

通过匹配可见文本点击原生 UI 元素。

## 描述

在当前 UI 层级中搜索文本或内容描述匹配给定字符串的元素，然后点击它。支持精确和部分文本匹配。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| text | string | ✓ | 要匹配的文本 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
