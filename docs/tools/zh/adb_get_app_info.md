# adb_get_app_info

获取已安装 Android 应用的详细信息。

## 描述

返回版本名、版本号、安装路径、数据目录、拆分 APK 和声明的权限。底层使用 `adb shell dumpsys package` 和 `adb shell pm path`。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| package | string | ✓ | 应用包名，例如 `com.example.myapp` |
| serial | string |  | 连接多个设备时的可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
