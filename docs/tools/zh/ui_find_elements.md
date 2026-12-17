# ui_find_elements

在当前视图层级中查找匹配给定条件的所有 UI 元素。

## 描述

搜索 UIAutomator2 UI 层级（或 WebView DOM）以查找匹配一个或多个条件的元素。支持 XPath、类名、文本、资源 ID、内容描述、包名和可点击性过滤。

当 `webview: true` 时，使用 CSS 选择器查询已连接的 WebView DOM。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号（仅原生 UI 模式） |
| xpath | string | ✓ | 原始 XPath 表达式。元素为 `<node>` 标签：`//node[@class="..."]` |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
