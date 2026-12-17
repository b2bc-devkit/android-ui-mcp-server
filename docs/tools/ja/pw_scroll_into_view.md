# pw_scroll_into_view

element.scrollIntoView() を使用して要素を表示可能なビューポート内にスクロールします。

## 説明

マッチした要素をスムーズな動作でビューポートの中央にスクロールします。画面外の要素を操作前に表示領域に持ってくるのに便利です。WebViewに注入されたPlaywright自動化エンジンを使用します。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | yes | — | 表示領域にスクロールする要素のCSS/Playwrightセレクタ |
| timeoutMs | number | | 30000 | CDP RPCのタイムアウト（ミリ秒） |
| packageName | string | | — | WebViewを明示的に選択するためのパッケージ名（省略可） |

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- スムーズな動作で要素をビューポートの中央にスクロールします
- 画面外の要素をクリックまたは検査する前に使用すると便利です

## 例

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": ".list-item:nth-child(42)", "timeoutMs": 10000 }
```
