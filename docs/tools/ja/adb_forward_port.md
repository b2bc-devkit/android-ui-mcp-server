# adb_forward_port

ホストマシンとAndroidデバイス間のADBポートフォワーディングを管理します。

## 説明

ホストマシンのローカルTCPポートをデバイスのポートまたは抽象ソケットにフォワードします。リバースフォワーディング（デバイス → ホスト）や、既存のフォワードのリスト表示・削除もサポートします。

### アクション

| アクション | 説明 |
|--------|-------------|
| `add` | `host tcp:<localPort>` → `device <remote>` のフォワード |
| `remove` | `localPort` のフォワーディングルールを削除 |
| `list` | すべてのアクティブなポートフォワードを一覧表示 |

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`、`remove`、または `list` |
| localPort | number | (add/remove) | ホスト側のTCPポート |
| remote | string | (add) | デバイスのターゲット（例: `tcp:8080` または `localabstract:my_socket`） |
| serial | string | | オプションのデバイスシリアル |

## 例

```json
{ "action": "add", "localPort": 8080, "remote": "tcp:8080" }
```

```json
{ "action": "list" }
```

```json
{ "action": "remove", "localPort": 8080 }
```
