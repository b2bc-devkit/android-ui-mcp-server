# pw_react_set_input

使用原生 setter 并分发 input/change 事件来设置 React 受控输入的值。

## 描述

使用原生值 setter 在 React 受控输入中设置值，并分发 `input`/`change` 事件以触发 React 状态更新。这绕过了 React 的合成事件系统，直接更新底层 DOM 输入的值，这对于忽略通过标准 DOM 变更进行的编程式 `value` 赋值的 React 受控组件是必需的。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 目标输入元素的 CSS 选择器 |
| serial | string |  | 可选设备序列号 |
| value | string | ✓ | 要在输入中设置的值 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 使用原生值 setter 绕过 React 的受控输入保护
- 默认分发 `input` 和 `change` 事件以触发 React 状态更新
- 使用 `events` 自定义设置值后要分发的事件

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "input[name='email']",
  "value": "user@example.com"
}
```
<!-- TOOL_EXAMPLES_END -->
