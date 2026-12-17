# ui_get_element_bounds

获取 UI 元素的边界框和中心坐标。

## 描述

在 UI 层次结构中搜索匹配给定条件的元素，并返回其屏幕边界（`left`、`top`、`right`、`bottom`）和中心坐标（`centerX`、`centerY`）。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| className | string | | Android 类名，例如 `android.widget.Button` |
| text | string | | 精确文本匹配 |
| resourceId | string | | 资源 ID，例如 `com.example:id/submit` |
| contentDesc | string | | 内容描述 / 无障碍标签 |
| packageName | string | | 包名过滤器 |
| xpath | string | | 原始 XPath，例如 `//node[@text="OK"]` |
| serial | string | | 可选设备序列号 |

至少需要提供一个过滤条件。

## 示例

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
