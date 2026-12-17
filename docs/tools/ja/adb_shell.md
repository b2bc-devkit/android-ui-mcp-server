# adb_shell

接続されたAndroidデバイス上でシェルコマンドを実行します。

## 説明

`adb shell` 経由で任意のシェルコマンドを実行し、その出力を返します。デバイス状態の照会、パッケージの管理、ファイルシステムの調査などに使用できます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| command | string | ✓ | 実行するシェルコマンド |
| runAs | string |  | `run-as <package>` コンテキストでコマンドを実行するオプションのパッケージ名 |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| timeoutMs | number |  | オプションのタイムアウト指定（ミリ秒） |
<!-- TOOL_PARAMETERS_END -->

## 主なコマンド

| コマンド | 説明 |
|---------|-------------|
| `pm list packages` | インストール済みのすべてのパッケージを一覧表示 |
| `pm list packages -3` | サードパーティパッケージのみ一覧表示 |
| `dumpsys battery` | バッテリー状態 |
| `getprop ro.build.version.release` | Androidバージョン |
| `settings get global airplane_mode_on` | グローバル設定を取得 |
| `input keyevent 26` | 電源ボタンを押下 |

## 例

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
