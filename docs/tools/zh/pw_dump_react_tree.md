# pw_dump_react_tree

React 树转储的别名，支持可选的 rootSelector/maxDepth/includeProps。返回可读的树摘要。

## 描述

将 React 组件树转储为可读的文本摘要。委托给 `pw_get_react_tree` 并渲染结果，可选择包含 props。适用于无需手动检查 fiber 即可理解基于 React 的 WebView 的组件层次结构。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| rootSelector | string | | — | 可选的根选择器（目前仅供参考；遍历从检测到的 React 根开始） |
| maxDepth | number | | 10 | 最大遍历深度 |
| includeProps | string[] | | — | 可选的 prop 名称列表，包含在文本输出中 |
| timeoutMs | number | | 30000 | CDP RPC 超时时间（毫秒） |
| packageName | string | | — | 可选的包名，用于显式选择 WebView |

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 使用 `maxDepth` 限制大型树的遍历深度
- 使用 `includeProps` 在输出中显示特定的 prop 值

## 示例

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 20, "includeProps": ["onClick", "disabled"] }
```
