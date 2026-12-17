# pw_react_click

ファイバーツリーを解決し、memoizedProps からハンドラーを直接呼び出すことでReactコンポーネントをクリックします。

## 説明

`pw_click` とは異なり、このツールはReactファイバーパスのみを使用し、DOMイベントはディスパッチされません。これは、合成 `MouseEvent` のディスパッチがルートコンテナのReactイベント委譲を通じて伝播しないReact 18+アプリに推奨されるアプローチです。

このツールは、マッチしたDOM要素からファイバーツリーを上方にたどり、`memoizedProps` 内の最も近いハンドラーを見つけ、合成イベントオブジェクトを渡して呼び出します。

CSSセレクタ（`selector`）または表示テキストコンテンツ（`textContent`）で要素を検索できます。`eventType` を使用して `onClick`（デフォルト）、`onContextMenu`、または `onMouseDown` をトリガーします。`maxFiberDepth` を使用してファイバーツリーの走査深度を制御します（デフォルト：15）。

`success`、`foundAt`（ファイバー深度）、`elementTag`、`handlerName` を返します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 対象要素を見つけるためのCSSセレクタ。`selector` または `textContent` のいずれかが必要 |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- DOMイベントはディスパッチされず、Reactハンドラーのみが直接呼び出されます
- React 18+アプリでは `pw_click` より推奨されます
- 対象に安定したCSSセレクタがない場合は `textContent` を使用してください

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
