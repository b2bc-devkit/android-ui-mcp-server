# pw_scroll

要素またはページを element.scrollBy() を使用して相対デルタでスクロールします。

## 説明

JavaScriptの `scrollBy()` を使用してWebView内をスクロールします。ネイティブなADBタッチジェスチャーを使用する `ui_swipe` とは異なり、CSSの `touch-action` や `pointer-events` がネイティブスワイプジェスチャーのWebViewコンテンツへの到達をブロックしている場合でも機能します。セレクタが指定されていない場合は、ドキュメントのスクロール要素（ページレベルのスクロール）をスクロールします。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | | — | スクロール可能な要素のCSS/Playwrightセレクタ（省略可 — デフォルトはページ） |
| deltaX | number | | 0 | 水平スクロール量（ピクセル単位、正の値 = 右方向） |
| deltaY | number | | 0 | 垂直スクロール量（ピクセル単位、正の値 = 下方向） |
| timeoutMs | number | | 30000 | CDP RPCのタイムアウト（ミリ秒） |
| packageName | string | | — | WebViewを明示的に選択するためのパッケージ名（省略可） |

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- CSSの `touch-action` や `pointer-events` がネイティブタッチジェスチャーをブロックしている場合でも機能します
- 正の値で下/右にスクロール、負の値で上/左にスクロールします
- `selector` を指定しない場合はページ全体をスクロールします

## 例

```json
{ "deltaY": 300 }
```

```json
{ "selector": ".scroll-container", "deltaY": 500 }
```

```json
{ "deltaY": -200 }
```
