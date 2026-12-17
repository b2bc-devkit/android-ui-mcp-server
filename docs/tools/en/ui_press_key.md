# ui_press_key

Send a key event to the Android device.

## Description

Sends a `KEYCODE_*` event via `adb shell input keyevent`. Supports named keys (e.g., `home`, `back`, `enter`, `volume_up`) and direct numeric key codes.

### Common Key Names

| Key | Description |
|-----|-------------|
| `home` | Home button (KEYCODE_HOME) |
| `back` | Back button (KEYCODE_BACK) |
| `enter` | Enter key |
| `space` | Space bar |
| `delete` / `backspace` | Delete/backspace |
| `volume_up` / `volume_down` | Volume keys |
| `power` | Power button |
| `dpad_up/down/left/right` | D-pad navigation |
| `copy` / `paste` / `cut` | Clipboard shortcuts |
| `screenshot` | Screenshot key |
| `app_switch` | Recent apps key |
| `escape` | Escape key |

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| keycode | string | ✓ | Android keycode to press (e.g. KEYCODE_BACK) |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
