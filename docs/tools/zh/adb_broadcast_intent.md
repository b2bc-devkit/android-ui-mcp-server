# adb_broadcast_intent

通过 `adb shell am broadcast` 发送 Android 广播 intent。

## 描述

向应用或整个系统发送广播 intent。可用于触发系统事件、测试广播接收器，或调用通过 intent 暴露的隐藏功能。

支持 string、integer、boolean 和 float 类型的 extras。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| action | string | ✓ | Intent action，例如 `android.intent.action.BOOT_COMPLETED` |
| extra | string |  | 可选的字符串 extra，格式为 'key=value'（通过 --es 传递） |
| serial | string |  | 连接多个设备时的目标设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
