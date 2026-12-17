# adb_start_activity

`adb shell am start` 経由でAndroid Activityを起動します。

## 説明

明示的（コンポーネント）または暗黙的（アクション/データ）インテントを使用してActivityを起動します。インテントextras（文字列、整数、ブール値）、インテントフラグ、Activityが完全に起動するまでの待機をサポートします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| action | string |  | インテントアクション（例: `android.intent.action.VIEW`）。単独または `packageName`/`activity` と併用。 |
| component | string | ✓ | コンポーネント名（例: 'com.example/.MainActivity'） |
| data | string |  | インテントデータURI（例: `https://example.com` または `package:com.example.app`）。 |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル。 |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
