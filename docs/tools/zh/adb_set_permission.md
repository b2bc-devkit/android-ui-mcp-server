# adb_set_permission

为已安装的应用授予或撤销 Android 运行时权限。

## 描述

底层使用 `adb shell pm grant/revoke <package> <permission>`。权限必须在应用的 `AndroidManifest.xml` 中声明。此工具仅适用于 `dangerous` 类型权限（运行时权限）；normal 和 signature 权限无法通过此方式更改。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| action | string | ✓ | `grant` 授予权限，`revoke` 撤销权限 |
| package | string | ✓ | 应用的包名，例如 `com.example.myapp` |
| permission | string | ✓ | 完整权限名，例如 `android.permission.CAMERA` |
| serial | string |  | 连接多个设备时的可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
