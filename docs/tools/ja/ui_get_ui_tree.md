# ui_get_ui_tree

現在の画面の完全なUIアクセシビリティツリーをダンプします。

## 説明

すべての表示可能なUI要素の生のUIAutomator2 XML階層を返します。画面全体の構造の理解、要素属性の検査、XPathセレクタの構築に役立ちます。

複雑な画面では出力が大きくなる場合があります。ターゲットを絞ったクエリには `ui_find_elements` または `ui_get_clickable_elements` を使用してください。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

```json
{}
```
