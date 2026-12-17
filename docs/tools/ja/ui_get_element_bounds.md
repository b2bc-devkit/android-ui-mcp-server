# ui_get_element_bounds

UI要素のバウンディングボックスと中心座標を取得します。

## 説明

UI階層内で指定された条件に一致する要素を検索し、その画面バウンディングボックス（`left`、`top`、`right`、`bottom`）と中心座標（`centerX`、`centerY`）を返します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | オプションのデバイスシリアル |
| xpath | string | ✓ | 生のXPath（例: `//node[@text="OK"]`） |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
