# ui_screenshot_element

截取特定 UI 元素的屏幕截图。

## 描述

仅截取由给定 XPath 选择器标识的 UI 元素所占用的屏幕区域。返回裁剪后元素区域的 base64 编码 PNG 图片。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 用于标识元素的 XPath 选择器 |
| serial | string | | 可选设备序列号 |

## 示例

```json
{ "selector": "//node[@resource-id='com.example:id/profileImage']" }
```

```json
{ "selector": "//node[@text='Submit']" }
```
