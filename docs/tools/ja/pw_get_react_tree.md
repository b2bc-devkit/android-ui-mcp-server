# pw_get_react_tree

接続されたWebViewからReactコンポーネントツリーを取得します。

## 説明

注入されたPlaywright自動化エンジン経由でReact Fiberツリーをトラバースし、コンポーネント階層のJSON表現を返します。ハイブリッドまたはReactベースのAndroidアプリでReactコンポーネントの構造、props、stateを調査するのに便利です。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| maxDepth | number | | — | トラバースするコンポーネントツリーの最大深度 |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒）。大きなツリーや遅いWebViewの場合は増やしてください |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 注意

- WebView内でアプリがReactを使用している必要があります
- 大きなツリーはシリアライズに時間がかかる場合があります — 必要に応じて `timeoutMs` を増やしてください
- 特定のコンポーネントを操作するには `pw_select_react_component` を使用してください

## 例

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 10, "timeoutMs": 60000 }
```
