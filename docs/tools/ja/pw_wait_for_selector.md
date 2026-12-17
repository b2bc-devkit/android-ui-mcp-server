# pw_wait_for_selector

Playwrightスタイルのセレクタに一致する要素がWebViewに表示されるまで待機します。

## 説明

注入されたPlaywright自動化エンジンを使用して、指定された要素が目的の状態（`attached` または `visible`）になるまでポーリングします。タイムアウトに達した場合はエラーをスローします。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwrightスタイルのセレクタ |
| timeout | number | | ブラウザデフォルト | Playwright操作のタイムアウト（ミリ秒） |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒）。WebViewやページの応答が遅い場合は増やしてください |
| state | string | | — | `attached` または `visible`。デフォルトはPlaywrightのデフォルト（`visible`） |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 注意

- `attached` — 要素がDOMに存在（非表示の可能性あり）
- `visible` — 要素がビューポートに表示されている

## 例

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
