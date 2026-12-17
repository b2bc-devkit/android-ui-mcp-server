# pw_press

WebView内の選択された要素のコンテキストでキーボードキーを押下します。

## 説明

注入されたPlaywright自動化エンジン経由で要素を特定し、指定されたキーボードキーを押下します。フォームの送信（Enter）、チェックボックスの切り替え（Space）、キーボードショートカットのトリガーに便利です。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| key | string | ✓ | 押下するキーボードキー（例: `Enter`、`Space`、`Tab`、`Escape`、`ArrowDown`） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "key": "Enter"
}
```
<!-- TOOL_EXAMPLES_END -->
