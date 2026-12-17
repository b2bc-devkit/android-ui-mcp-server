# ui_play_actions

以前に録画したUIアクションのシーケンスを再生します。

## 説明

デバイス上でUIアクションのリスト（クリック、タップ、スワイプ、テキスト入力、キー押下、待機）を再生します。アクションは直接指定するか、以前に保存された録画セッションから読み込むことができます。

アクションは元のタイミングで順番に再生されます（オプションの速度倍率あり）。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| actions | array<object> | ✓ | 再生するアクションオブジェクトの配列 |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## アクションフォーマット

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## 例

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
