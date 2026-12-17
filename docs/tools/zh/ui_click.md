# ui_click

点击 Android 设备上的 UI 元素。

## 描述

点击通过 XPath 选择器标识的 UI 元素，或在特定屏幕坐标处轻触。XPath 选择器基于实时的 UIAutomator2 UI 层级转储进行评估。

### 常见 XPath 模式

| 模式 | 示例 |
|---------|---------|
| 按文本 | `//node[@text='Button Text']` |
| 按资源 ID | `//node[@resource-id='com.example:id/submit']` |
| 按类 | `//node[@class='android.widget.Button']` |
| 按 content-desc | `//node[@content-desc='Menu']` |
| 组合 | `//node[@class='android.widget.Button' and @text='OK']` |
| 包含文本 | `//node[contains(@text, 'Hello')]` |

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| x | number |  | 直接轻触的 X 坐标 |
| xpath | string |  | 用于查找元素的 XPath 选择器 |
| y | number |  | 直接轻触的 Y 坐标 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
