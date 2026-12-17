# adb_run_as_shell

Androidの `run-as`（アプリケーションUIDコンテキスト）を使用してデバイス上でシェルコマンドを実行します。

## 説明

アプリ自体によって実行されたかのように、アプリ自身のUIDコンテキストでシェルコマンドを実行します。アプリプライベートファイルの読み取り、アプリの内部ストレージへのアクセス、アプリバンドルのバイナリの実行に便利です。

> **注意**: `run-as` はデバッグ可能なアプリでのみ動作します。リリースビルドやシステムアプリでは拒否される場合があります。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| command | string | ✓ | run-asコンテキスト下で実行するシェルコマンド |
| package | string | ✓ | run-asで実行するAndroidパッケージ名（例: `com.example.myapp`） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "command": "ls files"
}
```
<!-- TOOL_EXAMPLES_END -->
