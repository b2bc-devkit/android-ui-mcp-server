# pw_fill

使用 Playwright 风格的选择器用值填充输入元素。

## 描述

通过注入的 Playwright 自动化引擎在已连接的 WebView 中定位 input/textarea 元素，清除它，然后输入指定值。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | 定位输入元素的 Playwright 风格选择器 |
| value | string | ✓ | — | 要填充到输入框中的值 |
| timeout | number | | 浏览器默认值 | Playwright 操作超时（毫秒） |
| timeoutMs | number | | 30000 | CDP RPC 超时（毫秒）。当 WebView 或页面响应缓慢时增加此值 |
| packageName | string | | — | 可选包名，用于显式 WebView 选择 |

## 注意事项

- 填充前清除现有值
- 填充后使用 `pw_press` 配合 `Enter` 提交表单

## 示例

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
