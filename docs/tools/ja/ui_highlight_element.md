# ui_highlight_element

デバイス画面上のUI要素を視覚的にハイライトします。

## 説明

XPathで特定されたUI要素に色付きのオーバーレイまたはボーダーを描画します。スクリーンショットデバッグに役立ちます — ハイライト後にスクリーンショットを撮影して、どの要素がターゲットされたかを視覚的に確認できます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| xpath | string | ✓ | ハイライトする要素を特定するXPathセレクタ |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
