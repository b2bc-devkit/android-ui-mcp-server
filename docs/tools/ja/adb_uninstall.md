# adb_uninstall

接続されたAndroidデバイスからアプリケーションをアンインストールします。

## 説明

`adb uninstall` を使用して指定されたアプリをデバイスから削除します。オプションでアンインストール後にアプリのデータとキャッシュディレクトリを保持できます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| keepData | boolean |  | アンインストール後にアプリデータとキャッシュディレクトリを保持 |
| package | string | ✓ | アンインストールするアプリのパッケージ名（例: `com.example.app`） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
