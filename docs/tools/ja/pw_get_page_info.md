# pw_get_page_info

接続されているWebViewページの現在のURLとタイトルを取得します。

## 説明

`pw_eval` とは異なり、このツールはJavaScriptのevalを必要とせず、Content-Security-Policy（CSP）が `unsafe-eval` をブロックしている場合でも機能します。特権DevToolsコールであるCDP `Page.getNavigationHistory` コマンドを使用します。また、`pw_*` のevalベースのツールが機能しない原因となるCSPが使用されているかどうかを示す `cspBlocking` も報告します。

以下の用途に役立ちます：
- ハッシュルーティングまたはヒストリールーティングを使用するSPA（シングルページアプリ）で現在のURLを検出
- JavaScriptを実行せずにページタイトルを取得
- `pw_*` ツールのタイムアウト原因の診断（CSPブロック）

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- JavaScriptを実行しないため、厳格なCSP下でも機能します
- `url`、`title`、`cspBlocking` を報告します

## 例

```json
{}
```
