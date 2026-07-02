# pw_fill

Playwrightスタイルのセレクタを使用して入力要素に値を入力します。

## 説明

注入されたPlaywright自動化エンジン経由で接続されたWebView内のinput/textarea要素を特定し、クリアしてから指定された値を入力します。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | 入力要素をターゲットとするPlaywrightスタイルのセレクタ |
| value | string | ✓ | — | 入力に入力する値 |
| timeout | number | | ブラウザデフォルト | Playwright操作のタイムアウト（ミリ秒） |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒）。WebViewやページの応答が遅い場合は増やしてください |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 注意

- 入力前に既存の値をクリアします
- フォームを送信するには入力後に `pw_press` で `Enter` を押してください

## 例

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
