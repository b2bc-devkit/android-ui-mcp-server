# adb_app_logs

获取 Android 应用的全面分类日志。

## 描述

从多个来源检索日志并按类别整理：Java/Kotlin 应用日志、WebView/React Native/Capacitor JavaScript 控制台日志、原生 C/C++ NDK 日志、系统日志（ActivityManager、PackageManager）以及崩溃日志（FATAL EXCEPTIONS、ANR、原生崩溃）。

支持增量轮询（`incrementalMode`），仅返回自上次调用以来的日志——适用于持续监控且不会出现重复条目。

日志过滤使用 `adb logcat`，基于包名派生的 PID 进行过滤，确保仅返回目标应用的日志。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | 应用的包名，例如 `com.example.myapp` |
| lines | number | | 200 | 每个类别的最大日志行数 |
| logLevel | string | | `DEBUG` | 最低级别：`VERBOSE`、`DEBUG`、`INFO`、`WARN`、`ERROR`、`FATAL` |
| includeAppLogs | boolean | | true | 包含 Java/Kotlin 应用日志 |
| includeWebViewLogs | boolean | | true | 包含 WebView/React Native JS 控制台日志 |
| includeNativeLogs | boolean | | true | 包含原生 C/C++ NDK 日志 |
| includeSystemLogs | boolean | | true | 包含与应用相关的系统日志 |
| includeCrashLogs | boolean | | true | 包含崩溃日志和堆栈跟踪 |
| since | string | | — | 仅返回此时间戳之后的日志（例如 `"MM-DD HH:MM:SS.mmm"`，或相对时间如 `"1h"`、`"30m"`、`"5s"`） |
| incrementalMode | boolean | | false | 仅返回自上次调用此工具（针对此包）以来的日志 |
| clearBuffer | boolean | | false | 读取前清除 logcat 缓冲区 |
| serial | string | | — | 连接多个设备时的目标设备序列号 |

## 注意事项

- 如果同时启用 `includeWebViewLogs` 和 `includeAppLogs`，WebView 日志可能包含重复条目。
- `incrementalMode` 在 MCP 服务器会话生命周期内按包在内存中跟踪上次轮询的时间戳。
- 使用 `since` 进行一次性历史查询；使用 `incrementalMode` 进行重复轮询循环。

## 示例

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
