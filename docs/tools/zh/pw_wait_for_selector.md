# pw_wait_for_selector

等待匹配 Playwright 风格选择器的元素在 WebView 中出现。

## 描述

使用注入的 Playwright 自动化引擎轮询，直到指定元素处于所需状态（`attached` 或 `visible`）。如果达到超时则抛出异常。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 风格的选择器 |
| timeout | number | | 浏览器默认值 | Playwright 操作超时（毫秒） |
| timeoutMs | number | | 30000 | CDP RPC 超时（毫秒）。当 WebView 或页面响应缓慢时增加此值 |
| state | string | | — | `attached` 或 `visible`。默认为 Playwright 的默认值（`visible`） |
| packageName | string | | — | 可选包名，用于显式 WebView 选择 |

## 注意事项

- `attached` — 元素存在于 DOM 中（可能隐藏）
- `visible` — 元素在视口中可见

## 示例

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
