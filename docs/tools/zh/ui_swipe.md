# ui_swipe

在 Android 设备屏幕上执行滑动手势。

## 描述

模拟从一个坐标到另一个坐标的滑动。可用于滚动、滑动卡片、关闭通知以及其他基于手势的交互。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| startX | number | ✓ | 起始 X 坐标，以像素为单位 |
| startY | number | ✓ | 起始 Y 坐标，以像素为单位 |
| endX | number | ✓ | 结束 X 坐标，以像素为单位 |
| endY | number | ✓ | 结束 Y 坐标，以像素为单位 |
| duration | number | | 滑动持续时间，以毫秒为单位（默认：300） |
| serial | string | | 可选设备序列号 |

## 示例

向上滑动（向下滚动）：
```json
{ "startX": 540, "startY": 1400, "endX": 540, "endY": 400 }
```

向右滑动（返回）：
```json
{ "startX": 50, "startY": 960, "endX": 900, "endY": 960, "duration": 200 }
```
