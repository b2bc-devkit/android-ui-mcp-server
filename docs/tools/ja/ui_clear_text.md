# ui_clear_text

セレクタで入力フィールドのテキストをクリアします（ネイティブUIまたはWebView DOM）。

## 説明

**ネイティブモード**: セレクタでフィールドを特定し、クリックして、すべてのテキストを選択して削除します。セレクタが一致しない場合、フォールバックとして現在フォーカスされている `EditText` を自動的に検索します。

**WebViewモード**（`webview: true`）: CSSセレクタを使用して接続されたWebView DOM内のテキストをクリアします。

### セレクタフォーマット（ネイティブモード）

| フォーマット | 例 |
|--------|---------|
| プレーンテキスト（現在のフィールド値） | `Hello World` |
| リソースID | `@id:com.example:id/emailInput` |
| クラス名 | `@class:android.widget.EditText` |
| コンテンツ説明 | `@desc:Email address` |
| XPath | `//node[@text='...']` |

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | セレクタ（上記フォーマットを参照）。WebViewモードの場合はCSSセレクタを使用。 |
| webview | boolean | | `true` の場合、CSSセレクタを使用して接続されたWebView DOM内のテキストをクリア |
| serial | string | | オプションのデバイスシリアル |

## 例

```json
{ "selector": "@id:com.example:id/emailInput" }
```

```json
{ "selector": "#email-input", "webview": true }
```
