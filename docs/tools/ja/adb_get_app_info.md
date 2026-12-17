# adb_get_app_info

インストール済みAndroidアプリの詳細情報を取得します。

## 説明

バージョン名、バージョンコード、インストールパス、データディレクトリ、分割APK、宣言されたパーミッションを返します。内部で `adb shell dumpsys package` と `adb shell pm path` を使用します。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| packageName | string | ✓ | アプリのパッケージ名（例: `com.example.myapp`） |
| serial | string | | 複数デバイス接続時のオプションデバイスシリアル |

## 例

```json
{ "packageName": "com.example.myapp" }
```
