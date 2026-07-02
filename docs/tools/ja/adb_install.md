# adb_install

接続されたAndroidデバイスにAPKファイルをインストールします。

## 説明

指定されたAPKを `adb install` でインストールします。既存バージョンの上に再インストール（データ保持）や、インストール時にすべてのランタイムパーミッションを自動的に付与することをサポートします。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| apkPath | string | ✓ | — | インストールするAPKファイルのパス |
| reinstall | boolean | | false | 既にインストール済みの場合は再インストール（データを保持） |
| grantPermissions | boolean | | false | インストール時にすべてのランタイムパーミッションを付与 |
| serial | string | | — | 複数デバイス接続時のオプションデバイスシリアル |

## 例

```json
{ "apkPath": "/path/to/app-debug.apk" }
```

```json
{
  "apkPath": "/path/to/app-debug.apk",
  "reinstall": true,
  "grantPermissions": true
}
```
