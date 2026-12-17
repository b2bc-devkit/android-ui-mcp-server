# pw_dump_react_tree

オプションの rootSelector/maxDepth/includeProps を指定したReactツリーダンプのエイリアス。読みやすいツリーサマリーを返します。

## 説明

Reactコンポーネントツリーを読みやすいテキストサマリーとしてダンプします。`pw_get_react_tree` に委譲し、オプションのpropsを含めて結果をレンダリングします。ファイバーを手動で検査することなく、ReactベースのWebViewのコンポーネント階層を理解するのに役立ちます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string |  | ルート要素のCSSセレクタ（オプション — デフォルトはドキュメントのbody） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意事項

- アクティブなWebView接続が必要です（事前に `ui_webview connect` または任意の `pw_*` ツールを使用してください）
- 大きなツリーに対しては `maxDepth` を使用してトラバーサル深度を制限してください
- `includeProps` を使用して出力に特定のプロパティ値を表示してください

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
