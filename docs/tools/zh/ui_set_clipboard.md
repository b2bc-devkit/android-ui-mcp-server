# ui_set_clipboard

将 Android 剪贴板内容设置为给定的文本值。

## 描述

将给定文本写入设备剪贴板。之后用户或自动化可以通过 Ctrl+V / `ui_press_key paste` 粘贴该文本。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| text | string | ✓ | 要写入剪贴板的文本 |
| serial | string | | 连接多个设备时的可选设备序列号 |

## 示例

```json
{ "text": "Hello from clipboard!" }
```
