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
  "local": "tcp:8080",
  "remote": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
