# pw_dump_react_tree

React 树转储的别名，支持可选的 rootSelector/maxDepth/includeProps。返回可读的树摘要。

## 描述

将 React 组件树转储为可读的文本摘要。委托给 `pw_get_react_tree` 并渲染结果，可选择包含 props。适用于无需手动检查 fiber 即可理解基于 React 的 WebView 的组件层次结构。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string |  | 根元素的 CSS 选择器（可选——默认为文档 body） |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 使用 `maxDepth` 限制大型树的遍历深度
- 使用 `includeProps` 在输出中显示特定的 prop 值

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
