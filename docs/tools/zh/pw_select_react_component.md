# pw_select_react_component

使用 react= 选择器在 WebView 中选择 React 组件。

## 描述

使用 Playwright `react=` 选择器语法在已连接的 WebView 中查找并选择 React 组件。返回有关组件实例、其 props 和 DOM 节点的信息。在与 React 特定元素交互之前，此工具作为第一步很有用。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| query | string | ✓ | — | 格式为 `react=ComponentName[prop=value]` 的 React 选择器查询 |
| timeoutMs | number | | 30000 | CDP RPC 超时（毫秒） |
| packageName | string | | — | 可选包名，用于显式 WebView 选择 |

## 注意事项

- 组件名称区分大小写
- Prop 过滤器（`[prop=value]`）是可选的
- 先使用 `pw_get_react_tree` 发现组件名称

## 示例

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
