# pw_set_value

使用 Playwright 风格的选择器设置 WebView 中输入元素的值。

## 描述

通过注入的 Playwright 自动化引擎直接设置 input 元素的 `.value` 属性，并分发相应的事件（`input`、`change`）。与 `pw_fill` 不同，这是更底层的操作，可能绕过某些框架级别的事件处理器。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 风格的选择器 |
| value | string | ✓ | — | 要设置在输入元素上的值 |
| timeout | number | | 浏览器默认值 | Playwright 操作超时（毫秒） |
| timeoutMs | number | | 30000 | CDP RPC 超时（毫秒） |
| packageName | string | | — | 可选包名，用于显式 WebView 选择 |

## 注意事项

- 对于 React/Angular/Vue 输入框，优先使用 `pw_fill` 以正确触发框架变更检测
- 当需要直接属性赋值时使用 `pw_set_value`

## 示例

```json
{ "selector": "input#quantity", "value": "5" }
```
