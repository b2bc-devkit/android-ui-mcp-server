# ui_screenshot_element

特定のUI要素のスクリーンショットを撮影します。

## 説明

指定されたXPathセレクタで特定されたUI要素が占める画面領域のみをキャプチャします。クロップされた要素領域のbase64エンコードされたPNGを返します。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 要素を特定するXPathセレクタ |
| serial | string | | 複数デバイス接続時のオプションデバイスシリアル |

## 例

```json
{ "selector": "//node[@resource-id='com.example:id/profileImage']" }
```

```json
{ "selector": "//node[@text='Submit']" }
```
