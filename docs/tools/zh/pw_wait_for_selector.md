# pw_wait_for_selector

等待匹配 Playwright 风格选择器的元素在 WebView 中出现。

## 描述

使用注入的 Playwright 自动化引擎轮询，直到指定元素处于所需状态（`attached` 或 `visible`）。如果达到超时则抛出异常。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 风格的选择器 |
| serial | string |  | — | 可选设备序列号 |
| timeoutMs | number |  | `5000` | CDP RPC 超时（毫秒）。当 WebView 或页面响应缓慢时增加此值 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- `attached` — 元素存在于 DOM 中（可能隐藏）
- `visible` — 元素在视口中可见

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
