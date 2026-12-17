# pw_get_react_tree

接続されたWebViewからReactコンポーネントツリーを取得します。

## 説明

注入されたPlaywright自動化エンジン経由でReact Fiberツリーをトラバースし、コンポーネント階層のJSON表現を返します。ハイブリッドまたはReactベースのAndroidアプリでReactコンポーネントの構造、props、stateを調査するのに便利です。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 検査する要素のCSSセレクタ |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意

- WebView内でアプリがReactを使用している必要があります
- 大きなツリーはシリアライズに時間がかかる場合があります — 必要に応じて `timeoutMs` を増やしてください
- 特定のコンポーネントを操作するには `pw_select_react_component` を使用してください

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
