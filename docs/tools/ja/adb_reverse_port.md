# adb_reverse_port

デバイスからホストマシンへのADBリバースポートフォワーディングを管理します。

## 説明

Androidデバイス上のポートをホストマシン上のポートにリバースフォワードします。これにより、デバイス上で実行されるアプリが開発マシン上で実行されるサービス（例: ローカルAPIサーバー）に接続できます。

### アクション

| アクション | 説明 |
|--------|-------------|
| `add` | `device tcp:<remotePort>` → `host tcp:<localPort>` のフォワード |
| `remove` | リバースフォワーディングルールを削除 |
| `list` | すべてのアクティブなリバースフォワードを一覧表示 |

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| local | string | ✓ | ローカルエンドポイントの指定（例: 'tcp:8080'） |
| remote | string | ✓ | デバイスのターゲット（例: `tcp:8080` または `localabstract:my_socket`） |
| serial | string | ✓ | オプションのデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "serial": "emulator-5554",
  "remote": "tcp:8080",
  "local": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
