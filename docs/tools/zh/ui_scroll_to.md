# ui_scroll_to

滚动屏幕或可滚动容器，使元素进入可视区域。

## 描述

沿指定方向滚动，直到目标元素可见，或滚动到由选择器标识的特定元素。支持原生 UI 可滚动容器。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| xpath | string | ✓ | 要滚动到的目标元素的 XPath 选择器 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
