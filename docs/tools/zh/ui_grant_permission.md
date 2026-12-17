# ui_grant_permission

通过系统对话框或 ADB 向应用授予运行时权限。

## 描述

尝试向应用授予运行时权限。首先尝试查找并点击可见权限对话框中的相应按钮。如果没有对话框，则回退到 `adb shell pm grant`。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| packageName | string | ✓ | 应用的包名，例如 `com.example.myapp` |
| permission | string | ✓ | 完整权限名称，例如 `android.permission.CAMERA` |
| serial | string | | 可选设备序列号 |

## 示例

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.ACCESS_FINE_LOCATION"
}
```
