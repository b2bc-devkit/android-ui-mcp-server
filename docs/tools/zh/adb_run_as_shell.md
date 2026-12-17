# adb_run_as_shell

使用 Android `run-as`（应用 UID 上下文）在设备上执行 shell 命令。

## 描述

以应用本身的身份在其自己的 UID 上下文中运行 shell 命令。这对于读取应用私有文件、访问应用内部存储或运行应用捆绑的二进制文件很有用。

> **注意**：`run-as` 仅适用于可调试的应用。发布版本或系统应用可能会拒绝执行。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| command | string | ✓ | 在 run-as 上下文下执行的 shell 命令 |
| package | string | ✓ | 要以其身份运行的 Android 包名，例如 `com.example.myapp` |
| serial | string |  | 连接多个设备时的可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "command": "ls files"
}
```
<!-- TOOL_EXAMPLES_END -->
