# pw_dump_react_tree

オプションの rootSelector/maxDepth/includeProps を指定したReactツリーダンプのエイリアス。読みやすいツリーサマリーを返します。

## 説明

Reactコンポーネントツリーを読みやすいテキストサマリーとしてダンプします。`pw_get_react_tree` に委譲し、オプションのpropsを含めて結果をレンダリングします。ファイバーを手動で検査することなく、ReactベースのWebViewのコンポーネント階層を理解するのに役立ちます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| rootSelector | string | | — | ルートセレクタ（現在は情報提供のみ、トラバーサルは検出されたReactルートから開始） |
| maxDepth | number | | 10 | トラバーサルの最大深度 |
| includeProps | string[] | | — | テキスト出力に含めるプロパティ名のリスト（省略可） |
| timeoutMs | number | | 30000 | CDP RPCのタイムアウト（ミリ秒） |
| packageName | string | | — | WebViewを明示的に選択するためのパッケージ名（省略可） |

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- 大きなツリーに対しては `maxDepth` を使用してトラバーサル深度を制限してください
- `includeProps` を使用して出力に特定のプロパティ値を表示してください

## 例

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 20, "includeProps": ["onClick", "disabled"] }
```
