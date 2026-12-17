# pw_react_click

ファイバーツリーを解決し、memoizedProps からハンドラーを直接呼び出すことでReactコンポーネントをクリックします。

## 説明

`pw_click` とは異なり、このツールはReactファイバーパスのみを使用し、DOMイベントはディスパッチされません。これは、合成 `MouseEvent` のディスパッチがルートコンテナのReactイベント委譲を通じて伝播しないReact 18+アプリに推奨されるアプローチです。

このツールは、マッチしたDOM要素からファイバーツリーを上方にたどり、`memoizedProps` 内の最も近いハンドラーを見つけ、合成イベントオブジェクトを渡して呼び出します。

CSSセレクタ（`selector`）または表示テキストコンテンツ（`textContent`）で要素を検索できます。`eventType` を使用して `onClick`（デフォルト）、`onContextMenu`、または `onMouseDown` をトリガーします。`maxFiberDepth` を使用してファイバーツリーの走査深度を制御します（デフォルト：15）。

`success`、`foundAt`（ファイバー深度）、`elementTag`、`handlerName` を返します。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | | — | 対象要素を見つけるためのCSSセレクタ。`selector` または `textContent` のいずれかが必要 |
| textContent | string | | — | textContentがこの文字列を含む最も具体的な要素を見つけます。安定したCSSクラスを持たないReactコンポーネントには `selector` より推奨 |
| eventType | string | | click | 呼び出すReactイベントハンドラー：`click`（onClick）、`contextmenu`（onContextMenu）、または `mousedown`（onMouseDown） |
| maxFiberDepth | number | | 15 | ハンドラーを検索するためにReactファイバーツリーを何階層上にたどるか |
| payload | object | | — | マージする追加の合成イベントプロパティ（例：`{ clientX: 100, clientY: 200 }`） |
| timeout | number | | 30000 | `selector` 使用時に要素の可視性を待つタイムアウト（ミリ秒） |
| timeoutMs | number | | 30000 | CDP RPCのタイムアウト（ミリ秒） |
| packageName | string | | — | WebViewを明示的に選択するためのパッケージ名（省略可） |

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- DOMイベントはディスパッチされず、Reactハンドラーのみが直接呼び出されます
- React 18+アプリでは `pw_click` より推奨されます
- 対象に安定したCSSセレクタがない場合は `textContent` を使用してください

## 例

```json
{ "selector": "#submit" }
```

```json
{ "textContent": "Submit", "eventType": "click" }
```

```json
{ "textContent": "Menu", "eventType": "contextmenu" }
```
