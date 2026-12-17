# pw_get_react_tree

从已连接的 WebView 获取 React 组件树。

## 描述

通过注入的 Playwright 自动化引擎遍历 React Fiber 树，并返回组件层级的 JSON 表示。适用于检查混合或基于 React 的 Android 应用中的 React 组件结构、props 和 state。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| maxDepth | number | | — | 要遍历的最大组件树深度 |
| timeoutMs | number | | 30000 | CDP RPC 超时（毫秒）。对于大型树或慢速 WebView 增加此值 |
| packageName | string | | — | 可选包名，用于显式 WebView 选择 |

## 注意事项

- 要求应用在 WebView 中使用 React
- 大型树可能需要更长时间序列化——相应增加 `timeoutMs`
- 然后使用 `pw_select_react_component` 与特定组件交互

## 示例

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 10, "timeoutMs": 60000 }
```
