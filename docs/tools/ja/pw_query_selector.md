# pw_query_selector

WebView内でPlaywrightスタイルのセレクタに一致する最初のDOM要素を検索します。

## 説明

注入されたPlaywright自動化エンジンを使用して、セレクタに一致する最初の要素を特定します。要素のプロパティ、属性、バウンディングボックスを返します。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwrightスタイルのセレクタ（CSS、XPath、`text=`、`role=` など） |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒） |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 例

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
