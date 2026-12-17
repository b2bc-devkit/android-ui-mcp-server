# ui_highlight_element

在设备屏幕上视觉高亮显示 UI 元素。

## 描述

在由 XPath 标识的 UI 元素上绘制彩色覆盖层或边框。适用于截图调试——高亮后截取屏幕截图，以视觉确认目标元素。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 标识要高亮元素的 XPath 选择器 |
| serial | string | | 可选设备序列号 |

## 示例

```json
{ "selector": "//node[@text='Login']" }
```
