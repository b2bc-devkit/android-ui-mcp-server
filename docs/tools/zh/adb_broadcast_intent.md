# adb_broadcast_intent

通过 `adb shell am broadcast` 发送 Android 广播 intent。

## 描述

向应用或整个系统发送广播 intent。可用于触发系统事件、测试广播接收器，或调用通过 intent 暴露的隐藏功能。

支持 string、integer、boolean 和 float 类型的 extras。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | Intent action，例如 `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | 限制广播的目标包 |
| component | string | | — | 显式 component，例如 `com.example.app/.MyReceiver` |
| extras | object | | — | 键值对 extras（字符串、数字、布尔值） |
| serial | string | | — | 连接多个设备时的目标设备序列号 |

## 示例

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
