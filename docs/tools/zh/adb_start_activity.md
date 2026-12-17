# adb_start_activity

通过 `adb shell am start` 启动 Android Activity。

## 描述

使用显式（component）或隐式（action/data）intent 启动 activity。支持 intent extras（string、integer、boolean）、intent flags，以及等待 activity 完全启动。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| packageName | string | (或 action) | 应用包名，例如 `com.example.myapp`。除非设置了 `action`，否则必填。 |
| activity | string | | Activity 类名，例如 `.MainActivity` 或 `com.example.app.MainActivity`。与 `packageName` 组合形成 component。 |
| action | string | | Intent action，例如 `android.intent.action.VIEW`。可单独使用或与 `packageName`/`activity` 配合使用。 |
| data | string | | Intent data URI，例如 `https://example.com` 或 `package:com.example.app`。 |
| extras | object | | 作为 string extras 传递的键值对。数字作为 `--ei` 传递，布尔值作为 `--ez` 传递。 |
| flags | string | | 十六进制形式的 intent flags，例如 `0x10000000`（FLAG_ACTIVITY_NEW_TASK）。 |
| waitForLaunch | boolean | | 如果为 `true`，包含 `-W` flag，使命令等待 activity 完全启动。 |
| serial | string | | 连接多个设备时的可选设备序列号。 |

## 示例

打开特定 activity：
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

打开 URL：
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

打开应用设置：
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

传递 extras：
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
