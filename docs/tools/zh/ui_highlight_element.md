# ui_highlight_element

在设备屏幕上视觉高亮显示 UI 元素。

## 描述

在由 XPath 标识的 UI 元素上绘制彩色覆盖层或边框。适用于截图调试——高亮后截取屏幕截图，以视觉确认目标元素。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| xpath | string | ✓ | 标识要高亮元素的 XPath 选择器 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
