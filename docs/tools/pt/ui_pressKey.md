<!-- TODO: translate to Português -->
# ui_pressKey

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

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| key | string | ✓ | Key name (see table) or a numeric Android key code |
| serial | string | | Optional device serial |

## Examples

```json
{ "key": "home" }
```

```json
{ "key": "enter" }
```

```json
{ "key": "volume_up" }
```
