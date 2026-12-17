# pw_scroll

要素またはページを element.scrollBy() を使用して相対デルタでスクロールします。

## 説明

JavaScriptの `scrollBy()` を使用してWebView内をスクロールします。ネイティブなADBタッチジェスチャーを使用する `ui_swipe` とは異なり、CSSの `touch-action` や `pointer-events` がネイティブスワイプジェスチャーのWebViewコンテンツへの到達をブロックしている場合でも機能します。セレクタが指定されていない場合は、ドキュメントのスクロール要素（ページレベルのスクロール）をスクロールします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | 複数デバイス接続時のオプションデバイスシリアル |
| x | number |  | `0` | 水平スクロールオフセット（デフォルト0） |
| y | number |  | `0` | 垂直スクロールオフセット（デフォルト0） |
<!-- TOOL_PARAMETERS_END -->

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- CSSの `touch-action` や `pointer-events` がネイティブタッチジェスチャーをブロックしている場合でも機能します
- 正の値で下/右にスクロール、負の値で上/左にスクロールします
- `selector` を指定しない場合はページ全体をスクロールします

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x": 0,
  "y": 300
}
```
<!-- TOOL_EXAMPLES_END -->
