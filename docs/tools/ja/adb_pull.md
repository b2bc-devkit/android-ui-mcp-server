# adb_pull

接続されたAndroidデバイスからローカルマシンにファイルをプルします。

## 説明

`adb pull` を使用してデバイスのファイルシステムからローカルパスにファイルを転送します。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| remotePath | string | ✓ | デバイス上のパス（例: `/sdcard/DCIM/photo.jpg`） |
| localPath | string | ✓ | ファイルを保存するローカルパス |
| serial | string | | 複数デバイス接続時のオプションデバイスシリアル |

## 例

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
