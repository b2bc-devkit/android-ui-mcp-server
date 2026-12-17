# adb_pull

接続されたAndroidデバイスからローカルマシンにファイルをプルします。

## 説明

`adb pull` を使用してデバイスのファイルシステムからローカルパスにファイルを転送します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| localPath | string | ✓ | ファイルを保存するローカルパス |
| remotePath | string | ✓ | デバイス上のパス（例: `/sdcard/DCIM/photo.jpg`） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
