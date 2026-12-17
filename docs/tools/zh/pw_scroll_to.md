# pw_scroll_to

使用 element.scrollTo() 将元素（或页面）滚动到绝对位置。

## 描述

将滚动位置设置为精确的 x/y 坐标。如果未提供选择器，则滚动文档的滚动元素（页面级滚动）。使用 WebView 中注入的 Playwright 自动化引擎。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
| x | number | ✓ | 绝对水平滚动位置（像素） |
| y | number | ✓ | 绝对垂直滚动位置（像素） |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 设置绝对位置（与使用相对偏移量的 `pw_scroll` 不同）
- 使用 `x: 0, y: 0` 滚动回顶部

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 100,
  "y": 200
}
```
<!-- TOOL_EXAMPLES_END -->
