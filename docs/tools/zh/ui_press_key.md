# ui_press_key

向 Android 设备发送按键事件。

## 描述

通过 `adb shell input keyevent` 发送 `KEYCODE_*` 事件。支持命名按键（例如 `home`、`back`、`enter`、`volume_up`）和直接数字键码。

### 常用按键名称

| 按键 | 描述 |
|-----|-------------|
| `home` | Home 键（KEYCODE_HOME） |
| `back` | 返回键（KEYCODE_BACK） |
| `enter` | 回车键 |
| `space` | 空格键 |
| `delete` / `backspace` | 删除/退格键 |
| `volume_up` / `volume_down` | 音量键 |
| `power` | 电源键 |
| `dpad_up/down/left/right` | 方向键导航 |
| `copy` / `paste` / `cut` | 剪贴板快捷键 |
| `screenshot` | 截屏键 |
| `app_switch` | 最近应用键 |
| `escape` | Esc 键 |

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| keycode | string | ✓ | 按键名称（见上表）或数字 Android 键码 |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
