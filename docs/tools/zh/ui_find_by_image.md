# ui_find_by_image

通过在屏幕上匹配模板图像来查找 UI 元素。

## 描述

获取模板图像（来自文件路径或 base64 编码），并使用模板匹配在当前设备屏幕上搜索它。返回找到模板的屏幕坐标。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| templateBase64 | string | ✓ | Base64 编码的模板图像 |
| threshold | number |  | 匹配阈值（0–1）。越高 = 匹配越严格 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 模板图像应为与设备相同分辨率的屏幕裁剪部分。
- 较低的 `threshold` 值允许更宽松的匹配，但可能返回误报。

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "templateBase64": "<base64-encoded-image>"
}
```
<!-- TOOL_EXAMPLES_END -->
