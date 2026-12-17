# pw_react_click

通过解析 React fiber 树并直接从 memoizedProps 调用处理程序来点击 React 组件。

## 描述

与 `pw_click` 不同，此工具仅使用 React fiber 路径 — 不会分发任何 DOM 事件。这是 React 18+ 应用的推荐方法，因为在这些应用中，合成 `MouseEvent` 的分发不会通过 React 在根容器上的事件委托进行传播。

该工具从匹配的 DOM 元素沿 fiber 树向上遍历，在 `memoizedProps` 中查找最近的处理程序，并使用合成事件对象调用它。

支持通过 CSS 选择器（`selector`）或可见文本内容（`textContent`）查找元素。使用 `eventType` 触发 `onClick`（默认）、`onContextMenu` 或 `onMouseDown`。使用 `maxFiberDepth` 控制 fiber 树遍历的深度（默认：15）。

返回 `success`、`foundAt`（fiber 深度）、`elementTag` 和 `handlerName`。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 用于查找目标元素的 CSS 选择器。必须提供 `selector` 或 `textContent` 之一 |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 不会分发任何 DOM 事件 — 仅直接调用 React 处理程序
- 对于 React 18+ 应用，优先于 `pw_click` 使用
- 当目标元素没有稳定的 CSS 选择器时使用 `textContent`

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
