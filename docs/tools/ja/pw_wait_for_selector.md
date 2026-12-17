# pw_wait_for_selector

Playwrightスタイルのセレクタに一致する要素がWebViewに表示されるまで待機します。

## 説明

注入されたPlaywright自動化エンジンを使用して、指定された要素が目的の状態（`attached` または `visible`）になるまでポーリングします。タイムアウトに達した場合はエラーをスローします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwrightスタイルのセレクタ |
| serial | string |  | — | 複数デバイス接続時のオプションデバイスシリアル |
| timeoutMs | number |  | `5000` | CDP RPCタイムアウト（ミリ秒）。WebViewやページの応答が遅い場合は増やしてください |
<!-- TOOL_PARAMETERS_END -->

## 注意

- `attached` — 要素がDOMに存在（非表示の可能性あり）
- `visible` — 要素がビューポートに表示されている

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
