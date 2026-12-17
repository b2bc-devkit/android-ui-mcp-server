# ui_click_by_text

表示テキストに一致するネイティブUI要素をクリックします。

## 説明

現在のUI階層内でテキストまたはコンテンツ説明が指定された文字列に一致する要素を検索し、クリックします。完全一致と部分一致をサポートします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | オプションのデバイスシリアル |
| text | string | ✓ | 一致させるテキスト |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
