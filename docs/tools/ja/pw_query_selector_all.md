# pw_query_selector_all

WebView内でPlaywrightスタイルのセレクタに一致するすべてのDOM要素を検索します。

## 説明

注入されたPlaywright自動化エンジンを使用して、セレクタに一致するすべての要素を特定します。各要素のプロパティ、属性、バウンディングボックスを含むリストを返します。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwrightスタイルのセレクタ（CSS、XPath、`text=`、`role=` など） |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒） |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 例

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
