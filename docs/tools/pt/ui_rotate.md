<!-- TODO: translate to Português -->
# ui_rotate

Rotate the device screen.

## Description

Sets the screen orientation to portrait, landscape, or auto-rotation mode.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| orientation | string | ✓ | `portrait`, `landscape`, `portrait_reverse`, `landscape_reverse`, or `auto` |
| serial | string | | Optional device serial |

## Examples

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
