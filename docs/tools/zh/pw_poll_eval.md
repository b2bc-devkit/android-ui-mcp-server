# pw_poll_eval

重复运行 pw_eval 直到满足停止条件或达到 maxIterations。

## 描述

在 WebView 中重复计算 JavaScript 表达式，直到满足停止条件或达到 `maxIterations`。停止条件是一个 JavaScript 布尔表达式，使用当前迭代的局部变量 `result` 进行计算。适用于等待无法通过单次 eval 观察到的异步状态变化。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | 每次迭代中执行的 JavaScript 表达式 |
| intervalMs | number |  | `500` | 迭代之间的延迟（毫秒） |
| serial | string |  | — | 可选设备序列号 |
| timeoutMs | number |  | `5000` | 每次迭代的 evaluate RPC 超时时间 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- `stopCondition` 表达式可以访问绑定到当前迭代值的局部变量 `result`
- 使用 `returnAll: true` 检查完整的轮询历史

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "expression": "document.readyState"
}
```
<!-- TOOL_EXAMPLES_END -->
