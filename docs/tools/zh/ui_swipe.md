# ui_swipe

在 Android 设备屏幕上执行滑动手势。

## 描述

模拟从一个坐标到另一个坐标的滑动。可用于滚动、滑动卡片、关闭通知以及其他基于手势的交互。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| durationMs | number |  | 滑动持续时间，以毫秒为单位（默认：300） |
| serial | string |  | 可选设备序列号 |
| x1 | number | ✓ | 起始 X 坐标，以像素为单位 |
| x2 | number | ✓ | 结束 X 坐标，以像素为单位 |
| y1 | number | ✓ | 起始 Y 坐标，以像素为单位 |
| y2 | number | ✓ | 结束 Y 坐标，以像素为单位 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x1": 540,
  "y1": 1400,
  "x2": 540,
  "y2": 400
}
```
<!-- TOOL_EXAMPLES_END -->
