# ui_rotate

旋转设备屏幕。

## 描述

将屏幕方向设置为竖屏、横屏或自动旋转模式。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| direction | string | ✓ | 目标旋转方向. 允许的值: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
