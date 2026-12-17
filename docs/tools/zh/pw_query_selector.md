# pw_query_selector

在 WebView 中查找匹配 Playwright 风格选择器的第一个 DOM 元素。

## 描述

使用注入的 Playwright 自动化引擎定位匹配选择器的第一个元素。返回元素的属性、特性和边界框。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 风格的选择器（CSS、XPath、`text=`、`role=` 等） |
| timeoutMs | number | | 30000 | CDP RPC 超时（毫秒） |
| packageName | string | | — | 可选包名，用于显式 WebView 选择 |

## 示例

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
