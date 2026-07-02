# adb_run_as_shell

Androidの `run-as`（アプリケーションUIDコンテキスト）を使用してデバイス上でシェルコマンドを実行します。

## 説明

アプリ自体によって実行されたかのように、アプリ自身のUIDコンテキストでシェルコマンドを実行します。アプリプライベートファイルの読み取り、アプリの内部ストレージへのアクセス、アプリバンドルのバイナリの実行に便利です。

> **注意**: `run-as` はデバッグ可能なアプリでのみ動作します。リリースビルドやシステムアプリでは拒否される場合があります。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| packageName | string | ✓ | run-asで実行するAndroidパッケージ名（例: `com.example.myapp`） |
| command | string | ✓ | run-asコンテキスト下で実行するシェルコマンド |
| serial | string | | 複数デバイス接続時のオプションデバイスシリアル |

## 例

```json
{
  "packageName": "com.example.myapp",
  "command": "ls /data/user/0/com.example.myapp/files"
}
```

```json
{
  "packageName": "com.example.myapp",
  "command": "cat /data/user/0/com.example.myapp/shared_prefs/settings.xml"
}
```
