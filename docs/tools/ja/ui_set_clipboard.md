# ui_set_clipboard

Androidのクリップボードの内容を指定されたテキスト値に設定します。

## 説明

指定されたテキストをデバイスのクリップボードに書き込みます。テキストはユーザーまたは自動化によってCtrl+V / `ui_press_key paste` で貼り付けることができます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| text | string | ✓ | クリップボードに書き込むテキスト |
<!-- TOOL_PARAMETERS_END -->

## 例

```json
{ "text": "Hello from clipboard!" }
```
