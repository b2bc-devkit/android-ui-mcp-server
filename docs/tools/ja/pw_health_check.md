# pw_health_check

WebViewとページの応答性の健全性を確認します。

## 説明

WebView内で軽量なヘルスプローブを評価し、ページの読み込み状態、Reactの有無、DOMの準備状態、タイトル、URLを確認します。ラウンドトリップの応答時間も測定します。他の `pw_*` ツールを実行する前にWebViewが応答するかどうかを診断するのに役立ちます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- `pageLoaded`、`hasReact`、`domReady`、`title`、`url`、`lastResponseMs` を報告します
- `pw_*` ツールがタイムアウトする原因を診断するために使用します

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
