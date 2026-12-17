# pw_query_selector

WebView内でPlaywrightスタイルのセレクタに一致する最初のDOM要素を検索します。

## 説明

注入されたPlaywright自動化エンジンを使用して、セレクタに一致する最初の要素を特定します。要素のプロパティ、属性、バウンディングボックスを返します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwrightスタイルのセレクタ（CSS、XPath、`text=`、`role=` など） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
