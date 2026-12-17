# pw_press

在 WebView 中已选元素的上下文中按下键盘按键。

## 描述

通过注入的 Playwright 自动化引擎定位元素，并按下指定的键盘按键。适用于提交表单（Enter）、切换复选框（Space）或触发键盘快捷键。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| key | string | ✓ | 要按下的键盘按键（例如 `Enter`、`Space`、`Tab`、`Escape`、`ArrowDown`） |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "key": "Enter"
}
```
<!-- TOOL_EXAMPLES_END -->
