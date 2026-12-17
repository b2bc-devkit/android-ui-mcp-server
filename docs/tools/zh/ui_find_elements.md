# ui_find_elements

在当前视图层级中查找匹配给定条件的所有 UI 元素。

## 描述

搜索 UIAutomator2 UI 层级（或 WebView DOM）以查找匹配一个或多个条件的元素。支持 XPath、类名、文本、资源 ID、内容描述、包名和可点击性过滤。

当 `webview: true` 时，使用 CSS 选择器查询已连接的 WebView DOM。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| xpath | string | | 原始 XPath 表达式。元素为 `<node>` 标签：`//node[@class="..."]` |
| className | string | | Android 类名，例如 `android.widget.Button` |
| text | string | | 精确文本匹配 |
| textContains | string | | 部分文本匹配（子字符串） |
| resourceId | string | | 资源 ID，例如 `com.example:id/submit` |
| contentDesc | string | | 内容描述/无障碍标签 |
| packageName | string | | 包名过滤，例如 `com.example.app` |
| clickable | boolean | | 仅返回可点击的元素 |
| maxResults | number | | 要返回的最大元素数（默认：50） |
| webview | boolean | | 在已连接的 WebView DOM 中搜索而非原生 UI |
| cssSelector | string | | WebView 模式的 CSS 选择器（当 `webview: true` 时使用） |
| serial | string | | 可选设备序列号（仅原生 UI 模式） |

## 示例

查找所有按钮：
```json
{ "className": "android.widget.Button" }
```

按文本查找：
```json
{ "text": "Login" }
```

在 WebView 中按 CSS 查找：
```json
{ "webview": true, "cssSelector": "button.submit" }
```
