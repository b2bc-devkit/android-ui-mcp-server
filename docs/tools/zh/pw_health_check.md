# pw_health_check

检查 WebView 和页面响应的健康状态。

## 描述

在 WebView 中执行轻量级健康探测，检查页面加载状态、React 是否存在、DOM 就绪状态、标题和 URL。测量往返响应时间。适用于在运行其他 `pw_*` 工具之前诊断 WebView 是否响应。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | 可选的包名，用于显式选择 WebView |
| timeoutMs | number | | 30000 | RPC 超时时间（毫秒） |

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 报告 `pageLoaded`、`hasReact`、`domReady`、`title`、`url` 和 `lastResponseMs`
- 用于诊断 `pw_*` 工具超时的原因

## 示例

```json
{}
```

```json
{ "packageName": "com.example.app" }
```
