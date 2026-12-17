# ui_wait_for_activity

等待直到特定的 Android Activity 成为前台 Activity。

## 描述

以固定间隔轮询前台 Activity，直到匹配预期的 Activity 名称或达到超时时间。适用于在导航事件后等待，再与新屏幕交互。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| activity | string | ✓ | 要等待的 Activity 名称，例如 `com.example.app/.MainActivity` 或仅 `.MainActivity` |
| serial | string |  | 可选设备序列号 |
| timeoutMs | number |  | 最大等待时间，以毫秒为单位 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
