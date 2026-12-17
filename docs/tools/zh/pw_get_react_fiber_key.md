# pw_get_react_fiber_key

自动发现当前 WebView 中使用的 React 内部 fiber 键前缀。

## 描述

React 将 `__reactProps$<key>` 和 `__reactFiber$<key>` 等内部属性附加到 DOM 元素上，其中 `<key>` 是一个随机字符串，每次应用重新构建/重新安装时都会改变。此工具检查 `#root`（或 `document.body`）的第一个子元素并返回：
- `keys`：在元素上找到的所有 React 内部属性键
- `fiberKeyPrefix`：共享的随机后缀（例如 `abc123def`），可与 `pw_eval` 一起使用

一次调用即可替代手动 `pw_eval` 发现模式。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright 风格的选择器 |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- fiber 键前缀在每次应用重新构建/重新安装时都会改变 — 重新安装目标应用后请重新运行
- 将返回的 `fiberKeyPrefix` 与 `pw_eval` 配合使用以访问 React 内部结构

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
