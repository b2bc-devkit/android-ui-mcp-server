# ui_input_text

現在フォーカスされている、または選択されている入力フィールドにテキストを入力します。

## 説明

デバイスにテキスト入力を送信します。セレクタで特定の要素をターゲットにすることも、セレクタが指定されていない場合は現在フォーカスされているフィールドに入力することもできます。

ネイティブAndroid入力とWebView DOM入力の両方をサポートします。WebViewモードでは、value属性を設定し、input/changeイベントをディスパッチします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| text | string | ✓ | 入力するテキスト |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
