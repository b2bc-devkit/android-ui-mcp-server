# ui_find_by_image

通过在屏幕上匹配模板图像来查找 UI 元素。

## 描述

获取模板图像（来自文件路径或 base64 编码），并使用模板匹配在当前设备屏幕上搜索它。返回找到模板的屏幕坐标。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| templatePath | string | (或 base64) | — | 模板图像文件路径 |
| templateBase64 | string | (或 path) | — | Base64 编码的模板图像 |
| threshold | number | | 0.8 | 匹配阈值（0–1）。越高 = 匹配越严格 |
| returnAll | boolean | | false | 返回所有高于阈值的匹配。默认仅返回最佳匹配。 |
| serial | string | | — | 可选设备序列号 |

## 注意事项

- 模板图像应为与设备相同分辨率的屏幕裁剪部分。
- 较低的 `threshold` 值允许更宽松的匹配，但可能返回误报。

## 示例

```json
{
  "templatePath": "/path/to/button_template.png",
  "threshold": 0.9
}
```

```json
{
  "templateBase64": "<base64 string>",
  "returnAll": true,
  "threshold": 0.75
}
```
