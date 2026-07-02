# pw_click

使用 Playwright 风格的选择器点击 WebView 中的元素。

## 描述

通过注入的 Playwright 自动化引擎定位元素，然后点击它。支持所有 Playwright 选择器类型，包括 CSS、XPath、text 和 role 选择器。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 风格的选择器（CSS、XPath、`text=`、`role=` 等） |
| timeout | number | | 浏览器默认值 | Playwright 操作超时（毫秒） |
| timeoutMs | number | | 30000 | CDP RPC 超时（毫秒）。当 WebView 或页面响应缓慢时增加此值 |
| packageName | string | | — | 可选包名，用于显式 WebView 选择 |

## 注意事项

- 需要活动的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 使用 `timeout` 控制 Playwright 等待元素可点击的时间
- 使用 `timeoutMs` 控制等待注入脚本响应的时间

## 示例

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
