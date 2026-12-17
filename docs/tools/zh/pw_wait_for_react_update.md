# pw_wait_for_react_update

等待已连接 WebView 中发生 React Fiber 更新。

## 描述

通过注入的自动化引擎监听 React Fiber 提交事件。当 React state/props 更新周期完成时完成。适用于将自动化与异步 React 状态变更同步。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| timeout | number | | — | 等待 React Fiber 更新的最大时间（毫秒）（Playwright 端） |
| timeoutMs | number | | 30000 | CDP RPC 超时（毫秒）。应大于 `timeout` |
| packageName | string | | — | 可选包名，用于显式 WebView 选择 |

## 注意事项

- `timeoutMs` 应始终大于 `timeout`，以避免在 Playwright 超时之前发生 CDP 超时
- 在触发导致异步 React 状态变更的操作（例如按钮点击、API 调用）之后很有用

## 示例

```json
{ "timeout": 5000, "timeoutMs": 10000 }
```
