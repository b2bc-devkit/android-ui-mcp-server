# pw_set_value

Playwrightスタイルのセレクタを使用してWebView内の入力要素の値を設定します。

## 説明

注入されたPlaywright自動化エンジン経由で入力要素の `.value` プロパティを直接設定し、適切なイベント（`input`、`change`）をディスパッチします。`pw_fill` とは異なり、より低レベルであり、一部のフレームワークレベルのイベントハンドラをバイパスする場合があります。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwrightスタイルのセレクタ |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| value | string | ✓ | 入力要素に設定する値 |
<!-- TOOL_PARAMETERS_END -->

## 注意

- React/Angular/Vueの入力にはフレームワークの変更検出を適切にトリガーする `pw_fill` を推奨
- 直接のプロパティ割り当てが必要な場合は `pw_set_value` を使用

## 例

```json
{ "selector": "input#quantity", "value": "5" }
```
