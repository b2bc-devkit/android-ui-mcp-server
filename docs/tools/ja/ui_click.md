# ui_click

Androidデバイス上のUI要素をクリックします。

## 説明

XPathセレクタで特定されたUI要素をクリックするか、特定の画面座標をタップします。XPathセレクタはライブUIAutomator2 UI階層ダンプに対して評価されます。

### 一般的なXPathパターン

| パターン | 例 |
|---------|---------|
| テキストで | `//node[@text='Button Text']` |
| リソースIDで | `//node[@resource-id='com.example:id/submit']` |
| クラスで | `//node[@class='android.widget.Button']` |
| content-descで | `//node[@content-desc='Menu']` |
| 組み合わせ | `//node[@class='android.widget.Button' and @text='OK']` |
| テキストを含む | `//node[contains(@text, 'Hello')]` |

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | オプションのデバイスシリアル |
| x | number |  | 直接タップのX座標 |
| xpath | string |  | 要素を検索するXPathセレクタ |
| y | number |  | 直接タップのY座標 |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
