# ui_rotate

旋转设备屏幕。

## 描述

将屏幕方向设置为竖屏、横屏或自动旋转模式。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| orientation | string | ✓ | `portrait`、`landscape`、`portrait_reverse`、`landscape_reverse` 或 `auto` |
| serial | string | | 可选设备序列号 |

## 示例

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
