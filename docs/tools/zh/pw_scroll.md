# pw_scroll

使用 element.scrollBy() 滚动元素或页面到相对位置。

## 描述

使用 JavaScript `scrollBy()` 在 WebView 内滚动。与使用原生 ADB 触摸手势的 `ui_swipe` 不同，当 CSS `touch-action` 或 `pointer-events` 阻止原生滑动手势到达 WebView 内容时，此工具仍然有效。如果未提供选择器，则滚动文档的滚动元素（页面级滚动）。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | | — | 可滚动元素的 CSS/Playwright 选择器（可选 — 默认为页面） |
| deltaX | number | | 0 | 水平滚动偏移量（像素，正值 = 向右） |
| deltaY | number | | 0 | 垂直滚动偏移量（像素，正值 = 向下） |
| timeoutMs | number | | 30000 | CDP RPC 超时时间（毫秒） |
| packageName | string | | — | 可选的包名，用于显式选择 WebView |

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 即使 CSS `touch-action` 或 `pointer-events` 阻止原生触摸手势，也能正常工作
- 使用正值向下/向右滚动，负值向上/向左滚动
- 不指定 `selector` 时滚动整个页面

## 示例

```json
{ "deltaY": 300 }
```

```json
{ "selector": ".scroll-container", "deltaY": 500 }
```

```json
{ "deltaY": -200 }
```
