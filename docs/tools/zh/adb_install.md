# adb_install

在已连接的 Android 设备上安装 APK 文件。

## 描述

使用 `adb install` 安装给定的 APK。支持在现有版本上重新安装（保留数据），并在安装时自动授予所有运行时权限。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| apkPath | string | ✓ | — | 要安装的 APK 文件路径 |
| reinstall | boolean | | false | 如果已安装则重新安装（保留数据） |
| grantPermissions | boolean | | false | 安装期间授予所有运行时权限 |
| serial | string | | — | 连接多个设备时的可选设备序列号 |

## 示例

```json
{ "apkPath": "/path/to/app-debug.apk" }
```

```json
{
  "apkPath": "/path/to/app-debug.apk",
  "reinstall": true,
  "grantPermissions": true
}
```
