# pw_get_react_fiber_key

現在のWebViewで使用されているReact内部のファイバーキープレフィックスを自動検出します。

## 説明

Reactは `__reactProps$<key>` や `__reactFiber$<key>` のような内部プロパティをDOM要素に付与します。ここで `<key>` はアプリのリビルド/再インストールのたびに変化するランダムな文字列です。このツールは `#root`（または `document.body`）の最初の子要素を検査し、以下を返します：
- `keys`：要素上で見つかったすべてのReact内部プロパティキー
- `fiberKeyPrefix`：`pw_eval` で使用できる共通のランダムサフィックス（例：`abc123def`）

1回の呼び出しで手動の `pw_eval` 検出パターンを置き換えます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwrightスタイルのセレクタ |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- ファイバーキーのプレフィックスはアプリのリビルド/再インストールのたびに変化します — 対象アプリを再インストール後に再実行してください
- 返された `fiberKeyPrefix` を `pw_eval` と組み合わせて使用し、React内部にアクセスします

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
