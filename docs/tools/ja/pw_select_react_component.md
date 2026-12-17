# pw_select_react_component

`react=` セレクタを使用してWebView内のReactコンポーネントを選択します。

## 説明

Playwrightの `react=` セレクタ構文を使用して、接続されたWebView内のReactコンポーネントを検索して選択します。コンポーネントインスタンス、そのprops、DOMノードに関する情報を返します。React固有の要素を操作する前の最初のステップとして便利です。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwrightスタイルのセレクタ |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意

- コンポーネント名は大文字小文字を区別します
- Propフィルタ（`[prop=value]`）はオプションです
- コンポーネント名を確認するにはまず `pw_get_react_tree` を使用してください

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
