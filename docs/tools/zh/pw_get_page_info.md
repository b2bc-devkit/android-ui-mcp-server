# pw_get_page_info

获取已连接 WebView 页面的当前 URL 和标题。

## 描述

与 `pw_eval` 不同，此工具不需要 JavaScript eval，即使 Content-Security-Policy (CSP) 阻止 `unsafe-eval` 也能正常工作。它使用 CDP `Page.getNavigationHistory` 命令，这是一个特权 DevTools 调用。还会报告 `cspBlocking`，指示页面是否使用了会阻止基于 eval 的 `pw_*` 工具正常工作的 CSP。

适用于：
- 检测使用 hash 或 history 路由的 SPA（单页应用）中的当前 URL
- 无需执行 JavaScript 即可获取页面标题
- 诊断 `pw_*` 工具超时的原因（CSP 阻止）

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 不执行 JavaScript — 即使在严格的 CSP 下也能正常工作
- 报告 `url`、`title` 和 `cspBlocking`

## 示例

```json
{}
```
