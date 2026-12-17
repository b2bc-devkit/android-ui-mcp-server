# adb_install

在已连接的 Android 设备上安装 APK 文件。

## 描述

使用 `adb install` 安装给定的 APK。支持在现有版本上重新安装（保留数据），并在安装时自动授予所有运行时权限。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| apkPath | string | ✓ | 要安装的 APK 文件路径 |
| replace | boolean |  | 如果已安装则重新安装（保留数据） |
| serial | string |  | 连接多个设备时的可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "apkPath": "/path/to/app-debug.apk"
}
```
<!-- TOOL_EXAMPLES_END -->
