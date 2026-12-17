# adb_set_permission

インストール済みアプリのAndroidランタイムパーミッションを付与または取り消します。

## 説明

内部で `adb shell pm grant/revoke <package> <permission>` を使用します。パーミッションはアプリの `AndroidManifest.xml` に宣言されている必要があります。このツールは `dangerous` タイプのパーミッション（ランタイムパーミッション）のみ動作します。normal および signature パーミッションはこの方法では変更できません。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| action | string | ✓ | `grant` でパーミッションを許可、`revoke` で拒否 |
| package | string | ✓ | アプリのパッケージ名（例: `com.example.myapp`） |
| permission | string | ✓ | 完全なパーミッション名（例: `android.permission.CAMERA`） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
