# ui_launch_app

通过包名在 Android 设备上启动应用。

## 描述

使用包管理器查找并启动给定应用的主启动器 Activity。等同于在主屏幕上点击应用图标。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| package | string | ✓ | 要启动的应用包名，例如 `com.example.myapp` |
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
