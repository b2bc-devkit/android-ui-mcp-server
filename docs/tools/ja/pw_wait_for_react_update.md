# pw_wait_for_react_update

接続されたWebView内でReact Fiberの更新が発生するまで待機します。

## 説明

注入された自動化エンジン経由でReact Fiberコミットイベントをリッスンします。Reactのstate/props更新サイクルが完了したら解決します。非同期React state変更と自動化を同期するのに便利です。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| timeout | number | | — | React Fiber更新を待機する最大時間（ミリ秒）（Playwright側） |
| timeoutMs | number | | 30000 | CDP RPCタイムアウト（ミリ秒）。`timeout` より大きい必要があります |
| packageName | string | | — | 明示的なWebView選択用のオプションパッケージ名 |

## 注意

- Playwrightタイムアウトの前にCDPタイムアウトが発生するのを防ぐため、`timeoutMs` は常に `timeout` より大きくする必要があります
- 非同期React state変更を引き起こすアクション（ボタンクリック、API呼び出しなど）のトリガー後に便利です

## 例

```json
{ "timeout": 5000, "timeoutMs": 10000 }
```
