# ui_play_actions

回放之前录制的 UI 操作序列。

## 描述

在设备上回放一系列 UI 操作（点击、轻触、滑动、文本输入、按键、等待）。操作可以直接提供，也可以从之前保存的录制会话中加载。

操作按原始时序顺序回放（可选速度倍率）。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| actions | array<object> | ✓ | 要回放的操作对象数组 |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 操作格式

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "actions": [
    {
      "type": "click",
      "xpath": "//node[@text='Login']"
    }
  ]
}
```
<!-- TOOL_EXAMPLES_END -->
