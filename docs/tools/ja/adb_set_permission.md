# adb_set_permission

インストール済みアプリのAndroidランタイムパーミッションを付与または取り消します。

## 説明

内部で `adb shell pm grant/revoke <package> <permission>` を使用します。パーミッションはアプリの `AndroidManifest.xml` に宣言されている必要があります。このツールは `dangerous` タイプのパーミッション（ランタイムパーミッション）のみ動作します。normal および signature パーミッションはこの方法では変更できません。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | アプリのパッケージ名（例: `com.example.myapp`） |
| permission | string | ✓ | — | 完全なパーミッション名（例: `android.permission.CAMERA`） |
| action | string | | `grant` | `grant` でパーミッションを許可、`revoke` で拒否 |
| serial | string | | — | 複数デバイス接続時のオプションデバイスシリアル |

## 例

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
