# adb_forward_port

管理主机与 Android 设备之间的 ADB 端口转发。

## 描述

将主机上的本地 TCP 端口转发到设备上的端口或抽象 socket。还支持反向转发（设备 → 主机）以及列出或删除现有转发规则。

### 操作

| 操作 | 描述 |
|--------|-------------|
| `add` | 转发 `host tcp:<localPort>` → `device <remote>` |
| `remove` | 删除 `localPort` 的转发规则 |
| `list` | 列出所有活动的端口转发 |

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| local | string | ✓ | 本地端点规格，例如 'tcp:8080' |
| remote | string | ✓ | 设备目标，例如 `tcp:8080` 或 `localabstract:my_socket` |
| serial | string | ✓ | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "serial": "emulator-5554",
  "local": "tcp:8080",
  "remote": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
