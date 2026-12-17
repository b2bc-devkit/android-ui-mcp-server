# pw_react_set_input

ネイティブセッターと input/change イベントのディスパッチを使用して、React制御入力に値を設定します。

## 説明

ネイティブの値セッターを使用してReact制御入力に値を設定し、`input`/`change` イベントをディスパッチしてReactの状態更新をトリガーします。これはReactの合成イベントシステムをバイパスし、DOM入力の値を直接更新します。標準的なDOM変更によるプログラム的な `value` 代入を無視するReact制御コンポーネントに必要な手法です。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 対象の入力要素のCSSセレクタ |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| value | string | ✓ | 入力に設定する値 |
<!-- TOOL_PARAMETERS_END -->

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- ネイティブの値セッターを使用してReactの制御入力ガードをバイパスします
- デフォルトで `input` および `change` イベントをディスパッチしてReactの状態更新をトリガーします
- `events` を使用して値設定後にディスパッチするイベントをカスタマイズしてください

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "input[name='email']",
  "value": "user@example.com"
}
```
<!-- TOOL_EXAMPLES_END -->
