# adb_reverse_port

管理从设备到主机的 ADB 反向端口转发。

## 描述

将 Android 设备上的端口反向转发到主机上的端口。这允许设备上运行的应用连接到开发机器上运行的服务（例如本地 API 服务器）。

### 操作

| 操作 | 描述 |
|--------|-------------|
| `add` | 转发 `device tcp:<remotePort>` → `host tcp:<localPort>` |
| `remove` | 删除反向转发规则 |
| `list` | 列出所有活动的反向转发 |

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
  "remote": "tcp:8080",
  "local": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
