# pw_press

在 WebView 中已选元素的上下文中按下键盘按键。

## 描述

通过注入的 Playwright 自动化引擎定位元素，并按下指定的键盘按键。适用于提交表单（Enter）、切换复选框（Space）或触发键盘快捷键。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | 目标元素的 Playwright 风格选择器 |
| key | string | ✓ | — | 要按下的键盘按键（例如 `Enter`、`Space`、`Tab`、`Escape`、`ArrowDown`） |
| timeout | number | | 浏览器默认值 | Playwright 操作超时（毫秒） |
| timeoutMs | number | | 30000 | CDP RPC 超时（毫秒） |
| packageName | string | | — | 可选包名，用于显式 WebView 选择 |

## 示例

```json
{ "selector": "input[type='text']", "key": "Enter" }
```

```json
{ "selector": "#search", "key": "Escape" }
```
