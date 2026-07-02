# pw_find_interactive

查找交互式元素，可选包含 React 处理程序元数据。

## 描述

查询 WebView 中的所有交互式元素（按钮、输入框、链接、上下文菜单目标），提取其 CSS 路径、边界矩形和 React 处理程序类型，然后按请求的类别进行筛选。适用于无需手动检查 DOM 即可发现 WebView 中可点击或可聚焦的元素。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| filter | string | | all | 筛选交互式元素类型：`buttons`、`inputs`、`links`、`context-menu-targets` 或 `all` |
| timeoutMs | number | | 30000 | CDP RPC 超时时间（毫秒） |
| packageName | string | | — | 可选的包名，用于显式选择 WebView |

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 在可用时报告 React 处理程序元数据（例如 `onClick`、`onMouseDown`）
- 使用 `filter` 将结果缩小到特定元素类型

## 示例

```json
{ "filter": "buttons" }
```

```json
{ "filter": "all", "packageName": "com.example.app" }
```
