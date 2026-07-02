# pw_press

WebView内の選択された要素のコンテキストでキーボードキーを押下します。

## 説明

注入されたPlaywright自動化エンジン経由で要素を特定し、指定されたキーボードキーを押下します。フォームの送信（Enter）、チェックボックスの切り替え（Space）、キーボードショートカットのトリガーに便利です。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | ターゲット要素のPlaywrightスタイルセレクタ |
| key | string | ✓ | — | 押下するキーボードキー（例: `Enter`、`Space`、`Tab`、`Escape`、`ArrowDown`） |
| timeout | number | | ブラウザデフォルト | Playwright操作のタイムアウト（ミリ秒） |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒） |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 例

```json
{ "selector": "input[type='text']", "key": "Enter" }
```

```json
{ "selector": "#search", "key": "Escape" }
```
