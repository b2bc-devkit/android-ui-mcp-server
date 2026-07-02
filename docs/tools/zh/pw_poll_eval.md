# pw_poll_eval

重复运行 pw_eval 直到满足停止条件或达到 maxIterations。

## 描述

在 WebView 中重复计算 JavaScript 表达式，直到满足停止条件或达到 `maxIterations`。停止条件是一个 JavaScript 布尔表达式，使用当前迭代的局部变量 `result` 进行计算。适用于等待无法通过单次 eval 观察到的异步状态变化。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| expression | string | 是 | — | 每次迭代中执行的 JavaScript 表达式 |
| stopCondition | string | 是 | — | 使用当前迭代的局部变量 `result` 计算的 JavaScript 布尔表达式 |
| maxIterations | number | 是 | — | 最大轮询迭代次数 |
| intervalMs | number | 是 | — | 迭代之间的延迟（毫秒） |
| returnAll | boolean | | false | 为 true 时返回所有迭代结果；否则仅返回最后一个 |
| timeoutMs | number | | 30000 | 每次迭代的 evaluate RPC 超时时间 |
| packageName | string | | — | 可选的包名，用于显式选择 WebView |

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- `stopCondition` 表达式可以访问绑定到当前迭代值的局部变量 `result`
- 使用 `returnAll: true` 检查完整的轮询历史

## 示例

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
