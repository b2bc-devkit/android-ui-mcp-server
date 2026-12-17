# pw_get_text

获取 WebView 中元素的文本内容。

## 描述

通过注入的 Playwright 自动化引擎定位元素，并返回其完整文本内容（`element.textContent`），去除首尾空白。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright 风格的选择器 |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
