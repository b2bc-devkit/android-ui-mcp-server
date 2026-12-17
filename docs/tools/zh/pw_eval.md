# pw_eval

在已连接的 WebView 上下文中执行 JavaScript 表达式。

## 描述

通过注入的 Playwright 自动化引擎在 WebView 内执行 JavaScript。单表达式值按原样传递。多语句代码或包含变量声明（`var`/`let`/`const`）或 `return` 语句的代码会自动包装在 IIFE（`(function(){...})()`）中，除非表达式已经以此开头。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| expression | string | ✓ | 要执行的 JavaScript 表达式 |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 返回值序列化为 JSON
- 对于需要在顶层使用 `await` 的更复杂脚本，请使用 `pw_inject_script`
- IIFE 自动包装会自动处理大多数多语句情况

## 示例

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
