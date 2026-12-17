# pw_get_react_tree

从已连接的 WebView 获取 React 组件树。

## 描述

通过注入的 Playwright 自动化引擎遍历 React Fiber 树，并返回组件层级的 JSON 表示。适用于检查混合或基于 React 的 Android 应用中的 React 组件结构、props 和 state。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 要检查的元素的 CSS 选择器 |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 要求应用在 WebView 中使用 React
- 大型树可能需要更长时间序列化——相应增加 `timeoutMs`
- 然后使用 `pw_select_react_component` 与特定组件交互

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
