# pw_inject_script

通过 Chrome DevTools Protocol 在已连接的 WebView 中注入并执行 JavaScript。

## 描述

使用 CDP 的 `Runtime.evaluate` 在 WebView 页面上下文中执行任意 JavaScript 代码。支持 `await` 用于异步操作。与 `pw_eval` 不同，脚本直接执行而不进行 IIFE 包装，可完全控制执行上下文。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| script | string | ✓ | — | 要执行的 JavaScript 代码。可使用 `await` |
| packageName | string | | — | 当存在多个 WebView 时，用于显式 WebView 选择的可选包名 |

## 注意事项

- 脚本在 WebView 的页面上下文中运行，可访问 `window`、`document` 等
- 支持在顶层使用 `await`（CDP 处理异步执行）
- 返回值被序列化并作为结果返回

## 示例

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
