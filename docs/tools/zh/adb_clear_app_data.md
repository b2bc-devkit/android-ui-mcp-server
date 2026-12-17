# adb_clear_app_data

使用 `adb shell pm clear` 清除应用的用户数据和缓存。

## 描述

等同于进入 **设置 → 应用 → [应用] → 清除存储**。应用将重置为出厂状态：所有文件、数据库、SharedPreferences 和缓存都将被删除。应用不会被卸载；它仍保持安装状态，但没有用户数据。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| package | string | ✓ | 要清除的应用包名，例如 `com.example.myapp` |
| serial | string |  | 连接多个设备时的可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 此操作不可逆——所有应用数据将被永久删除。
- 清除前不会停止应用；Android 会自动处理此过程。

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
