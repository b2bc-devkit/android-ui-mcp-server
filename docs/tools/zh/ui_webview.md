# ui_webview

使用 Chrome DevTools Protocol (CDP) 与 WebView 内容交互。

## 描述

提供多命令接口，用于自动化 Android WebView 内的 Web 内容。支持通过包名连接特定 WebView、执行 JavaScript、查询 DOM 元素、导航、截取屏幕截图以及读取控制台日志。

此工具能够自动化通过标准 UIAutomator 无法访问的 Web 内容，包括混合应用、应用内浏览器、React Native、Cordova 和其他基于 Web 的 UI 框架。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| command | string | ✓ | 以下之一：`list`、`connect`、`disconnect`、`querySelector`、`click`、`type`、`evaluate`、`getText`、`findByText`、`screenshot`、`getSource`、`navigate`、`getConsoleLog`、`clearConsoleLog` |
| limit | number |  | `getConsoleLog` 返回的最近日志行数 |
| packageName | string |  | 用于 `connect` 的包名。如果省略，则自动连接第一个可用的 WebView |
| script | string |  | 用于 `evaluate` 的 JavaScript 代码 |
| selector | string |  | 用于 `querySelector` / `click` 的 CSS 选择器 |
| serial | string |  | 可选设备序列号 |
| text | string |  | 用于 `type` / `findByText` 的文本 |
| url | string |  | 用于 `navigate` 的 URL |
<!-- TOOL_PARAMETERS_END -->

## 命令

| 命令 | 描述 |
|---------|-------------|
| `list` | 列出所有可调试的 WebView |
| `connect` | 连接到特定 WebView（通过包名） |
| `disconnect` | 断开当前 WebView 连接 |
| `querySelector` | 通过 CSS 选择器查找元素 |
| `click` | 通过 CSS 选择器点击元素 |
| `type` | 在聚焦的元素中输入文本 |
| `evaluate` | 执行 JavaScript 并返回结果 |
| `getText` | 获取页面的所有文本内容 |
| `findByText` | 查找包含特定文本的元素 |
| `screenshot` | 截取 WebView 内容的屏幕截图 |
| `getSource` | 获取页面的完整 HTML 源码 |
| `navigate` | 导航到指定 URL |
| `getConsoleLog` | 获取已捕获的控制台日志条目 |
| `clearConsoleLog` | 清除控制台日志缓冲区 |

## 示例

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
