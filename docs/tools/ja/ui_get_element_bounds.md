# ui_get_element_bounds

UI要素のバウンディングボックスと中心座標を取得します。

## 説明

UI階層内で指定された条件に一致する要素を検索し、その画面バウンディングボックス（`left`、`top`、`right`、`bottom`）と中心座標（`centerX`、`centerY`）を返します。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| className | string | | Androidクラス名（例: `android.widget.Button`） |
| text | string | | 完全テキスト一致 |
| resourceId | string | | リソースID（例: `com.example:id/submit`） |
| contentDesc | string | | コンテンツ説明 / アクセシビリティラベル |
| packageName | string | | パッケージ名フィルタ |
| xpath | string | | 生のXPath（例: `//node[@text="OK"]`） |
| serial | string | | オプションのデバイスシリアル |

少なくとも1つのフィルタ条件を指定する必要があります。

## 例

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
