# pw_scroll_into_view

使用 element.scrollIntoView() 将元素滚动到可见视口内。

## 描述

以平滑滚动行为将匹配的元素滚动到视口中心。适用于在交互之前将屏幕外的元素带入视野。使用 WebView 中注入的 Playwright 自动化引擎。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | 是 | — | 要滚动到视口中的元素的 CSS/Playwright 选择器 |
| timeoutMs | number | | 30000 | CDP RPC 超时时间（毫秒） |
| packageName | string | | — | 可选的包名，用于显式选择 WebView |

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 以平滑滚动行为将元素滚动到视口中心
- 在点击或检查屏幕外元素之前非常有用

## 示例

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": ".list-item:nth-child(42)", "timeoutMs": 10000 }
```
