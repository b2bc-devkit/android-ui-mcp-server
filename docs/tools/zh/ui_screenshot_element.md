# ui_screenshot_element

截取特定 UI 元素的屏幕截图。

## 描述

仅截取由给定 XPath 选择器标识的 UI 元素所占用的屏幕区域。返回裁剪后元素区域的 base64 编码 PNG 图片。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| xpath | string | ✓ | 用于标识元素的 XPath 选择器 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
