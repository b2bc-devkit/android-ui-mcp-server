# ui_get_element_bounds

获取 UI 元素的边界框和中心坐标。

## 描述

在 UI 层次结构中搜索匹配给定条件的元素，并返回其屏幕边界（`left`、`top`、`right`、`bottom`）和中心坐标（`centerX`、`centerY`）。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| xpath | string | ✓ | 原始 XPath，例如 `//node[@text="OK"]` |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
