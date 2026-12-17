# adb_get_permissions

列出包声明和请求的所有权限，包括授权状态。

## 描述

返回应用 `AndroidManifest.xml` 中声明的所有权限、每个权限是被授予还是被拒绝，以及权限类型（`dangerous`、`normal`、`signature` 或 `unknown`）。

无需阅读 logcat 噪音即可调试权限相关问题。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| package | string | ✓ | 包名，例如 `com.example.app` |
| serial | string |  | 设备序列号（可选，省略时使用第一个设备） |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
