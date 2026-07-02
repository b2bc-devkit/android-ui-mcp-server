# adb_uninstall

接続されたAndroidデバイスからアプリケーションをアンインストールします。

## 説明

`adb uninstall` を使用して指定されたアプリをデバイスから削除します。オプションでアンインストール後にアプリのデータとキャッシュディレクトリを保持できます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | アンインストールするアプリのパッケージ名（例: `com.example.app`） |
| keepData | boolean | | false | アンインストール後にアプリデータとキャッシュディレクトリを保持 |
| serial | string | | — | 複数デバイス接続時のオプションデバイスシリアル |

## 例

```json
{ "packageName": "com.example.app" }
```

```json
{ "packageName": "com.example.app", "keepData": true }
```
