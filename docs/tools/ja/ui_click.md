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

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | (またはx/y) | 要素を検索するXPathセレクタ |
| x | number | (またはselector) | 直接タップのX座標 |
| y | number | (またはselector) | 直接タップのY座標 |
| serial | string | | オプションのデバイスシリアル |

## 例

```json
{ "selector": "//node[@text='Login']" }
```

```json
{ "x": 540, "y": 960 }
```
