# adb_hot_reload

热重载已重新构建的 APK，保留应用数据和权限。

## 描述

在现有安装之上安装新 APK（保留应用数据和权限），然后停止并重新启动应用。这比完全重新安装更快，并且避免丢失用户数据或重新授予权限。

此工具在 MCP 服务器会话生命周期内将上次使用的 `apkPath` 和 `packageName` 缓存在内存中。在同一会话中重复调用时，可以省略两者并重用缓存值——只需在首次调用后不带参数调用 `adb_hot_reload` 即可。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| apkPath | string |  | Local path to the rebuilt APK. Optional after the first call — the last used path per package is cached for the server session |
| package | string |  | 应用的包名。首次调用时必填；后续调用会缓存。 |
| serial | string |  | 连接多个设备时的可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 如果应用尚未安装，工具将回退到全新安装。
- 缓存仅在当前 MCP 服务器会话期间持续；重启服务器以重置。

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
