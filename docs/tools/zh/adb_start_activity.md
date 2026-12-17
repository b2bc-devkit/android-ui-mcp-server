# adb_start_activity

通过 `adb shell am start` 启动 Android Activity。

## 描述

使用显式（component）或隐式（action/data）intent 启动 activity。支持 intent extras（string、integer、boolean）、intent flags，以及等待 activity 完全启动。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| action | string |  | Intent action，例如 `android.intent.action.VIEW`。可单独使用或与 `packageName`/`activity` 配合使用。 |
| component | string | ✓ | 组件名称，例如 'com.example/.MainActivity' |
| data | string |  | Intent data URI，例如 `https://example.com` 或 `package:com.example.app`。 |
| serial | string |  | 连接多个设备时的可选设备序列号。 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
