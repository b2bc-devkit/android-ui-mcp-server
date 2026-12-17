# pw_inject_script

Chrome DevTools Protocol経由で接続されたWebViewにJavaScriptを注入して実行します。

## 説明

CDPの `Runtime.evaluate` を使用してWebViewのページコンテキストで任意のJavaScriptコードを実行します。非同期操作の `await` をサポートします。`pw_eval` とは異なり、スクリプトはIIFEラップなしで直接実行され、実行コンテキストを完全に制御できます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| script | string | ✓ | — | 実行するJavaScriptコード。`await` 使用可能 |
| packageName | string | | — | 複数のWebViewが存在する場合の明示的なWebView選択用オプションパッケージ名 |

## 注意

- スクリプトは `window`、`document` などにアクセスできるWebViewのページコンテキストで実行されます
- トップレベルの `await` をサポートします（CDPが非同期評価を処理）
- 戻り値はシリアライズされて結果として返されます

## 例

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
