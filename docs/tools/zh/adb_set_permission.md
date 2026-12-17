# adb_set_permission

为已安装的应用授予或撤销 Android 运行时权限。

## 描述

底层使用 `adb shell pm grant/revoke <package> <permission>`。权限必须在应用的 `AndroidManifest.xml` 中声明。此工具仅适用于 `dangerous` 类型权限（运行时权限）；normal 和 signature 权限无法通过此方式更改。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | 应用的包名，例如 `com.example.myapp` |
| permission | string | ✓ | — | 完整权限名，例如 `android.permission.CAMERA` |
| action | string | | `grant` | `grant` 授予权限，`revoke` 撤销权限 |
| serial | string | | — | 连接多个设备时的可选设备序列号 |

## 示例

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
