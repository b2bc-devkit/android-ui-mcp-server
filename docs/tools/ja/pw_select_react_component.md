# pw_select_react_component

`react=` セレクタを使用してWebView内のReactコンポーネントを選択します。

## 説明

Playwrightの `react=` セレクタ構文を使用して、接続されたWebView内のReactコンポーネントを検索して選択します。コンポーネントインスタンス、そのprops、DOMノードに関する情報を返します。React固有の要素を操作する前の最初のステップとして便利です。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| query | string | ✓ | — | `react=ComponentName[prop=value]` 形式のReactセレクタクエリ |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒） |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 注意

- コンポーネント名は大文字小文字を区別します
- Propフィルタ（`[prop=value]`）はオプションです
- コンポーネント名を確認するにはまず `pw_get_react_tree` を使用してください

## 例

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
