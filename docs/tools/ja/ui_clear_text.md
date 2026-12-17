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

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | オプションのデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
