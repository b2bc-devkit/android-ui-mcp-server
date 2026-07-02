# pw_click

Playwrightスタイルのセレクタを使用してWebView内の要素をクリックします。

## 説明

注入されたPlaywright自動化エンジン経由で要素を特定し、クリックします。CSS、XPath、テキスト、ロールセレクタを含むすべてのPlaywrightセレクタタイプをサポートします。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwrightスタイルのセレクタ（CSS、XPath、`text=`、`role=` など） |
| timeout | number | | ブラウザデフォルト | Playwright操作のタイムアウト（ミリ秒） |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒）。WebViewやページの応答が遅い場合は増やしてください |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 注意

- アクティブなWebView接続が必要です（`ui_webview connect` または任意の `pw_*` ツールを先に使用）
- `timeout` でPlaywrightが要素がクリック可能になるまで待機する時間を制御
- `timeoutMs` で注入されたスクリプトの応答を待機する時間を制御

## 例

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
