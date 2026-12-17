# pw_poll_eval

停止条件が満たされるか maxIterations に達するまで pw_eval を繰り返し実行します。

## 説明

停止条件が満たされるか `maxIterations` に達するまで、WebView内でJavaScript式を繰り返し評価します。停止条件は、現在の反復のローカル変数 `result` を用いて評価されるJavaScriptのブール式です。単一のevalでは観察できない非同期の状態変化を待機するのに役立ちます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | 各反復で実行されるJavaScript式 |
| intervalMs | number |  | `500` | 反復間の遅延（ミリ秒） |
| serial | string |  | — | 複数デバイス接続時のオプションデバイスシリアル |
| timeoutMs | number |  | `5000` | evaluateの反復ごとのRPCタイムアウト |
<!-- TOOL_PARAMETERS_END -->

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- `stopCondition` 式は、現在の反復の値にバインドされたローカル `result` 変数にアクセスできます
- `returnAll: true` を使用してポーリングの全履歴を確認してください

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "expression": "document.readyState"
}
```
<!-- TOOL_EXAMPLES_END -->
