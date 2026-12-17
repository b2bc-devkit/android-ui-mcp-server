# ui_find_elements

現在のビュー階層内で指定された条件に一致するすべてのUI要素を検索します。

## 説明

UIAutomator2 UI階層（またはWebView DOM）を検索し、1つ以上の条件に一致する要素を見つけます。XPath、クラス名、テキスト、リソースID、コンテンツ説明、パッケージ名、クリック可能性フィルタをサポートします。

`webview: true` の場合、CSSセレクタを使用して接続されたWebView DOMをクエリします。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| xpath | string | | 生のXPath式。要素は `<node>` タグ: `//node[@class="..."]` |
| className | string | | Androidクラス名（例: `android.widget.Button`） |
| text | string | | 完全テキスト一致 |
| textContains | string | | 部分テキスト一致（サブストリング） |
| resourceId | string | | リソースID（例: `com.example:id/submit`） |
| contentDesc | string | | コンテンツ説明 / アクセシビリティラベル |
| packageName | string | | パッケージ名フィルタ（例: `com.example.app`） |
| clickable | boolean | | クリック可能な要素のみ返す |
| maxResults | number | | 返す最大要素数（デフォルト: 50） |
| webview | boolean | | ネイティブUIの代わりに接続されたWebView DOMを検索 |
| cssSelector | string | | WebViewモード用CSSセレクタ（`webview: true` 時に使用） |
| serial | string | | オプションのデバイスシリアル（ネイティブUIモードのみ） |

## 例

すべてのボタンを検索:
```json
{ "className": "android.widget.Button" }
```

テキストで検索:
```json
{ "text": "Login" }
```

WebView内をCSSで検索:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
