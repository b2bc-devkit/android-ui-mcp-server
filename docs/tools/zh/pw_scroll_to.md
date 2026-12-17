# pw_scroll_to

使用 element.scrollTo() 将元素（或页面）滚动到绝对位置。

## 描述

将滚动位置设置为精确的 x/y 坐标。如果未提供选择器，则滚动文档的滚动元素（页面级滚动）。使用 WebView 中注入的 Playwright 自动化引擎。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | | — | 可滚动元素的 CSS/Playwright 选择器（可选 — 默认为页面） |
| x | number | | 0 | 绝对水平滚动位置（像素） |
| y | number | | 0 | 绝对垂直滚动位置（像素） |
| timeoutMs | number | | 30000 | CDP RPC 超时时间（毫秒） |
| packageName | string | | — | 可选的包名，用于显式选择 WebView |

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 设置绝对位置（与使用相对偏移量的 `pw_scroll` 不同）
- 使用 `x: 0, y: 0` 滚动回顶部

## 示例

```json
{ "x": 0, "y": 0 }
```

```json
{ "selector": ".scroll-container", "x": 0, "y": 500 }
```
