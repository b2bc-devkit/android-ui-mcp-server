# ui_find_elements

現在のビュー階層内で指定された条件に一致するすべてのUI要素を検索します。

## 説明

UIAutomator2 UI階層（またはWebView DOM）を検索し、1つ以上の条件に一致する要素を見つけます。XPath、クラス名、テキスト、リソースID、コンテンツ説明、パッケージ名、クリック可能性フィルタをサポートします。

`webview: true` の場合、CSSセレクタを使用して接続されたWebView DOMをクエリします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | オプションのデバイスシリアル（ネイティブUIモードのみ） |
| xpath | string | ✓ | 生のXPath式。要素は `<node>` タグ: `//node[@class="..."]` |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
