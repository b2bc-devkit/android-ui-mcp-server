# ui_screenshot_region

截取屏幕特定区域的屏幕截图。

## 描述

截取全屏截图并裁剪到指定的像素区域。返回 base64 编码的 PNG 图片。适用于无需 UI 元素选择器即可截取特定区域。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| height | number | ✓ | 区域高度，以像素为单位 |
| serial | string |  | 可选设备序列号 |
| width | number | ✓ | 区域宽度，以像素为单位 |
| x | number | ✓ | 区域左边缘，以像素为单位 |
| y | number | ✓ | 区域上边缘，以像素为单位 |
<!-- TOOL_PARAMETERS_END -->

## 示例

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
