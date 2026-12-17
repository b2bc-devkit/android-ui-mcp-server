# ui_play_actions

回放之前录制的 UI 操作序列。

## 描述

在设备上回放一系列 UI 操作（点击、轻触、滑动、文本输入、按键、等待）。操作可以直接提供，也可以从之前保存的录制会话中加载。

操作按原始时序顺序回放（可选速度倍率）。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| actions | array | （或 sessionId） | 要回放的操作对象数组 |
| sessionId | string | （或 actions） | 要回放的之前录制会话的 ID |
| speedMultiplier | number | | 回放速度倍率（例如 `2` = 2 倍速，`0.5` = 半速） |
| serial | string | | 可选设备序列号 |

## 操作格式

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## 示例

```json
{
  "sessionId": "session-abc123",
  "speedMultiplier": 1.5
}
```
