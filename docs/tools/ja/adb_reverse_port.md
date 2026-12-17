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

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`、`remove`、または `list` |
| remotePort | number | (add/remove) | デバイス側のTCPポート |
| localPort | number | (add) | フォワード先のホスト側TCPポート |
| serial | string | | オプションのデバイスシリアル |

## 例

```json
{ "action": "add", "remotePort": 3000, "localPort": 3000 }
```

```json
{ "action": "list" }
```
