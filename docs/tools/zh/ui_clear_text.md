# ui_clear_text

通过选择器清除输入框中的文本（原生 UI 或 WebView DOM）。

## 描述

在 **原生模式**下：通过选择器定位字段，点击它，全选文本，然后删除。如果选择器不匹配，自动尝试查找当前聚焦的 `EditText` 作为回退。

在 **WebView 模式**（`webview: true`）下：使用 CSS 选择器在已连接的 WebView DOM 中清除文本。

### 选择器格式（原生模式）

| 格式 | 示例 |
|--------|---------|
| 纯文本（当前字段值） | `Hello World` |
| 资源 ID | `@id:com.example:id/emailInput` |
| 类名 | `@class:android.widget.EditText` |
| 内容描述 | `@desc:Email address` |
| XPath | `//node[@text='...']` |

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 选择器（见上方格式）。对于 WebView 模式，使用 CSS 选择器。 |
| webview | boolean | | 如果为 `true`，使用 CSS 选择器在已连接的 WebView DOM 中清除文本 |
| serial | string | | 可选设备序列号 |

## 示例

```json
{ "selector": "@id:com.example:id/emailInput" }
```

```json
{ "selector": "#email-input", "webview": true }
```
