# pw_find_interactive

オプションのReactハンドラーメタデータを含むインタラクティブな要素を検索します。

## 説明

WebView内のすべてのインタラクティブな要素（ボタン、入力、リンク、コンテキストメニューターゲット）をクエリし、CSSパス、バウンディングレクト、Reactハンドラーの種類を抽出して、要求されたカテゴリでフィルタリングします。DOMを手動で検査することなく、WebView内でクリックやフォーカスが可能な要素を発見するのに役立ちます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| filter | string | | all | インタラクティブ要素の種類でフィルタリング：`buttons`、`inputs`、`links`、`context-menu-targets`、または `all` |
| timeoutMs | number | | 30000 | CDP RPCのタイムアウト（ミリ秒） |
| packageName | string | | — | WebViewを明示的に選択するためのパッケージ名（省略可） |

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- 利用可能な場合、Reactハンドラーメタデータ（例：`onClick`、`onMouseDown`）を報告します
- `filter` を使用して結果を特定の要素種に絞り込んでください

## 例

```json
{ "filter": "buttons" }
```

```json
{ "filter": "all", "packageName": "com.example.app" }
```
