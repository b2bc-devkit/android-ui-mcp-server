# pw_eval

接続されたWebViewコンテキストでJavaScript式を評価します。

## 説明

注入されたPlaywright自動化エンジン経由でWebView内でJavaScriptを実行します。単一式の値はそのまま渡されます。複文のコード、または変数宣言（`var`/`let`/`const`）や `return` 文を含むコードは、式が既にIIFEで始まっていない限り、自動的にIIFE（`(function(){...})()`）でラップされます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | 評価するJavaScript式 |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒）。結果がゆっくり生成されるスクリプトの場合は増やしてください |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 注意

- 戻り値はJSONにシリアライズされます
- トップレベルで `await` が必要なより複雑なスクリプトには `pw_inject_script` を使用してください
- IIFE自動ラップにより、ほとんどの複文ケースが自動的に処理されます

## 例

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
