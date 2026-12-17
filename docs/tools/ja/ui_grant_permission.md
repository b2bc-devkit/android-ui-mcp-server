# ui_grant_permission

システムダイアログまたはADB経由でアプリにランタイムパーミッションを付与します。

## 説明

アプリにランタイムパーミッションの付与を試みます。まず、表示中のパーミッションダイアログ内の適切なボタンを検索してクリックします。ダイアログが存在しない場合は、`adb shell pm grant` にフォールバックします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| package | string | ✓ | アプリのパッケージ名（例: `com.example.myapp`） |
| permission | string | ✓ | 完全なパーミッション名（例: `android.permission.CAMERA`） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```
<!-- TOOL_EXAMPLES_END -->
