# ui_screenshot_element

特定のUI要素のスクリーンショットを撮影します。

## 説明

指定されたXPathセレクタで特定されたUI要素が占める画面領域のみをキャプチャします。クロップされた要素領域のbase64エンコードされたPNGを返します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| xpath | string | ✓ | 要素を特定するXPathセレクタ |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
