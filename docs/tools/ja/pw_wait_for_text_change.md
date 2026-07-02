# pw_wait_for_text_change

要素のテキストが contains/notContains 条件に一致するまで待機します。

## 説明

設定可能な間隔でWebView内の要素のテキストコンテンツをポーリングし、条件が満たされるまで待機します。テキストが特定の文字列を含むようになるまで（`containsText`）、またはテキストが特定の文字列を含まなくなるまで（`notContainsText`）待機できます。両方の条件を組み合わせることもできます。ポーリングはタイムアウトが経過するまで続行されます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | | body | テキストを観察する対象のセレクタ |
| containsText | string | | — | テキストがこの文字列を含むまで待機 |
| notContainsText | string | | — | テキストがこの文字列を含まなくなるまで待機 |
| timeoutMs | number | yes | — | 最大待機時間（ミリ秒） |
| pollIntervalMs | number | | 3000 | ポーリング間隔（ミリ秒） |
| packageName | string | | — | WebViewを明示的に選択するためのパッケージ名（省略可） |

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- `containsText` または `notContainsText` の少なくとも一方を指定してください
- 両方の条件を組み合わせ可能 — 両方が満たされるとポーリングが停止します
- タイムアウトが経過しても一致しない場合は `matched: false`（`success: true` と共に）を返します

## 例

```json
{
  "selector": ".status",
  "containsText": "Ready",
  "timeoutMs": 30000
}
```

```json
{
  "selector": "#modal",
  "notContainsText": "Loading",
  "timeoutMs": 60000,
  "pollIntervalMs": 1000
}
```
