# pw_click

Playwrightスタイルのセレクタを使用してWebView内の要素をクリックします。

## 説明

注入されたPlaywright自動化エンジン経由で要素を特定し、クリックします。CSS、XPath、テキスト、ロールセレクタを含むすべてのPlaywrightセレクタタイプをサポートします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwrightスタイルのセレクタ（CSS、XPath、`text=`、`role=` など） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意

- アクティブなWebView接続が必要です（`ui_webview connect` または任意の `pw_*` ツールを先に使用）
- `timeout` でPlaywrightが要素がクリック可能になるまで待機する時間を制御
- `timeoutMs` で注入されたスクリプトの応答を待機する時間を制御

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
