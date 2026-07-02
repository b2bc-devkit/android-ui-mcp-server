# pw_poll_eval

停止条件が満たされるか maxIterations に達するまで pw_eval を繰り返し実行します。

## 説明

停止条件が満たされるか `maxIterations` に達するまで、WebView内でJavaScript式を繰り返し評価します。停止条件は、現在の反復のローカル変数 `result` を用いて評価されるJavaScriptのブール式です。単一のevalでは観察できない非同期の状態変化を待機するのに役立ちます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| expression | string | yes | — | 各反復で実行されるJavaScript式 |
| stopCondition | string | yes | — | 現在の反復のローカル変数 `result` で評価されるJavaScriptブール式 |
| maxIterations | number | yes | — | ポーリングの最大反復回数 |
| intervalMs | number | yes | — | 反復間の遅延（ミリ秒） |
| returnAll | boolean | | false | trueの場合、すべての反復結果を返します。それ以外の場合は最後の結果のみ |
| timeoutMs | number | | 30000 | evaluateの反復ごとのRPCタイムアウト |
| packageName | string | | — | WebViewを明示的に選択するためのパッケージ名（省略可） |

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- `stopCondition` 式は、現在の反復の値にバインドされたローカル `result` 変数にアクセスできます
- `returnAll: true` を使用してポーリングの全履歴を確認してください

## 例

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
