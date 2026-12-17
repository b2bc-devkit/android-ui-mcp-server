# adb_push

ローカルマシンから接続されたAndroidデバイスにファイルをプッシュします。

## 説明

`adb push` を使用してローカルファイルをデバイスのファイルシステムに転送します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| localPath | string | ✓ | プッシュするファイルのローカルパス |
| remotePath | string | ✓ | ファイルを保存するデバイス上のリモートパス |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
