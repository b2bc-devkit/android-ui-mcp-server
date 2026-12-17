# ui_wait_for_element

UI要素が画面に表示されるまで待機します。

## 説明

指定された要素が表示されるか、タイムアウトに達するまでポーリングします。ネイティブUIAutomatorモードとWebView DOMモードの両方で動作します。ナビゲーション、コンテンツの読み込み、または非同期状態変更後の待機に役立ちます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | ネイティブ: XPath（`//...`）、`@id:`、`@desc:`、`@class:`、`@text:`、またはプレーンテキスト。`webview: true` の場合はCSSセレクタ |
| timeoutMs | number | | 10000 | 最大待機時間（ミリ秒） |
| webview | boolean | | false | `true` の場合、接続されたWebView DOM内のCSSセレクタを待機します |
| serial | string | | — | 複数デバイス接続時のオプションデバイスシリアル |

## 注意

- WebViewモードでは、事前に `ui_webview connect` を呼び出す必要があります
- 成功時に要素情報（bounds、属性）を返します
- タイムアウトに達して要素が見つからなかった場合はエラーを返します

## 例

```json
{ "selector": "@id:loadingSpinner", "timeoutMs": 15000 }
```

```json
{ "selector": ".dashboard-content", "webview": true, "timeoutMs": 10000 }
```
