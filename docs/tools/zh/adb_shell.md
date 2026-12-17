# adb_shell

在已连接的 Android 设备上执行 shell 命令。

## 描述

通过 `adb shell` 运行任意 shell 命令并返回其输出。可用于查询设备状态、管理包、检查文件系统等。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| command | string | ✓ | 要执行的 shell 命令 |
| runAs | string |  | 通过 `run-as <package>` 上下文执行命令的可选包名 |
| serial | string |  | 连接多个设备时的可选设备序列号 |
| timeoutMs | number |  | 可选的超时提示（毫秒） |
<!-- TOOL_PARAMETERS_END -->

## 常用命令

| 命令 | 描述 |
|---------|-------------|
| `pm list packages` | 列出所有已安装的包 |
| `pm list packages -3` | 仅列出第三方包 |
| `dumpsys battery` | 电池状态 |
| `getprop ro.build.version.release` | Android 版本 |
| `settings get global airplane_mode_on` | 获取全局设置 |
| `input keyevent 26` | 按下电源键 |

## 示例

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
