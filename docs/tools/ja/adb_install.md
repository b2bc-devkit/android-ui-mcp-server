# adb_install

接続されたAndroidデバイスにAPKファイルをインストールします。

## 説明

指定されたAPKを `adb install` でインストールします。既存バージョンの上に再インストール（データ保持）や、インストール時にすべてのランタイムパーミッションを自動的に付与することをサポートします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| apkPath | string | ✓ | インストールするAPKファイルのパス |
| replace | boolean |  | 既にインストール済みの場合は再インストール（データを保持） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "apkPath": "/path/to/app-debug.apk"
}
```
<!-- TOOL_EXAMPLES_END -->
