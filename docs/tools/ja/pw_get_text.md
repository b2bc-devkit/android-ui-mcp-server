# pw_get_text

WebView内の要素のテキストコンテンツを取得します。

## 説明

注入されたPlaywright自動化エンジン経由で要素を特定し、その完全なテキストコンテンツ（`element.textContent`）を前後の空白をトリミングして返します。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwrightスタイルのセレクタ |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒） |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 例

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
