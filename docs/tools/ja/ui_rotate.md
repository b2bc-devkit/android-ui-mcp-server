# ui_rotate

デバイス画面を回転します。

## 説明

画面の向きをポートレート、ランドスケープ、または自動回転モードに設定します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| direction | string | ✓ | 目標の回転方向. 使用可能な値: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
