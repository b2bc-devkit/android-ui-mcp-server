# ui_scroll_to

滚动屏幕或可滚动容器，使元素进入可视区域。

## 描述

沿指定方向滚动，直到目标元素可见，或滚动到由选择器标识的特定元素。支持原生 UI 可滚动容器。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| selector | string | | 要滚动到的目标元素的 XPath 选择器 |
| direction | string | | 滚动方向：`up`、`down`、`left`、`right` |
| scrollSteps | number | | 滚动步数（默认：5） |
| containerSelector | string | | 可滚动容器的 XPath（默认为第一个可滚动视图） |
| serial | string | | 可选设备序列号 |

## 示例

向下滚动直到元素可见：
```json
{ "selector": "//node[@text='Footer']", "direction": "down" }
```

在水平列表中向左滚动：
```json
{ "direction": "left", "scrollSteps": 3 }
```
