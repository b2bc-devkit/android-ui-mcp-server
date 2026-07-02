# adb_run_as_shell

使用 Android `run-as`（应用 UID 上下文）在设备上执行 shell 命令。

## 描述

以应用本身的身份在其自己的 UID 上下文中运行 shell 命令。这对于读取应用私有文件、访问应用内部存储或运行应用捆绑的二进制文件很有用。

> **注意**：`run-as` 仅适用于可调试的应用。发布版本或系统应用可能会拒绝执行。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| packageName | string | ✓ | 要以其身份运行的 Android 包名，例如 `com.example.myapp` |
| command | string | ✓ | 在 run-as 上下文下执行的 shell 命令 |
| serial | string | | 连接多个设备时的可选设备序列号 |

## 示例

```json
{
  "packageName": "com.example.myapp",
  "command": "ls /data/user/0/com.example.myapp/files"
}
```

```json
{
  "packageName": "com.example.myapp",
  "command": "cat /data/user/0/com.example.myapp/shared_prefs/settings.xml"
}
```
