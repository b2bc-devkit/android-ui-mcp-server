# ui_input_text

現在フォーカスされている、または選択されている入力フィールドにテキストを入力します。

## 説明

デバイスにテキスト入力を送信します。セレクタで特定の要素をターゲットにすることも、セレクタが指定されていない場合は現在フォーカスされているフィールドに入力することもできます。

ネイティブAndroid入力とWebView DOM入力の両方をサポートします。WebViewモードでは、value属性を設定し、input/changeイベントをディスパッチします。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| text | string | ✓ | 入力するテキスト |
| selector | string | | 入力前にフォーカスするXPathセレクタ（ネイティブ）またはCSSセレクタ（WebView） |
| webview | boolean | | `true` の場合、WebView DOM要素に入力します |
| serial | string | | 複数デバイス接続時のオプションデバイスシリアル |

## 例

フォーカスされたフィールドに入力:
```json
{ "text": "hello@example.com" }
```

特定の要素をターゲット:
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

WebViewに入力:
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
