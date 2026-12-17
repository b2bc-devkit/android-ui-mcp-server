# adb_clear_app_data

`adb shell pm clear` を使用してアプリのユーザーデータとキャッシュをクリアします。

## 説明

**設定 → アプリ → [アプリ] → ストレージをクリア** に移動するのと同等です。アプリは初期状態にリセットされます: すべてのファイル、データベース、SharedPreferences、キャッシュが削除されます。アプリはアンインストールされず、ユーザーデータなしのインストール済み状態のまま残ります。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| package | string | ✓ | クリアするアプリのパッケージ名（例: `com.example.myapp`） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意

- この操作は取り消せません — すべてのアプリデータが完全に削除されます。
- クリア前にアプリは停止されません。Androidが自動的に処理します。

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
