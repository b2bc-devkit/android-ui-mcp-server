# adb_start_activity

`adb shell am start` 経由でAndroid Activityを起動します。

## 説明

明示的（コンポーネント）または暗黙的（アクション/データ）インテントを使用してActivityを起動します。インテントextras（文字列、整数、ブール値）、インテントフラグ、Activityが完全に起動するまでの待機をサポートします。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| packageName | string | (またはaction) | アプリのパッケージ名（例: `com.example.myapp`）。`action` が設定されていない場合は必須。 |
| activity | string | | Activityクラス名（例: `.MainActivity` または `com.example.app.MainActivity`）。`packageName` と組み合わせてコンポーネントを形成します。 |
| action | string | | インテントアクション（例: `android.intent.action.VIEW`）。単独または `packageName`/`activity` と併用。 |
| data | string | | インテントデータURI（例: `https://example.com` または `package:com.example.app`）。 |
| extras | object | | 文字列extrasとして渡すキーと値のペア。数値は `--ei`、ブール値は `--ez` として渡されます。 |
| flags | string | | 16進数のインテントフラグ（例: `0x10000000`（FLAG_ACTIVITY_NEW_TASK））。 |
| waitForLaunch | boolean | | `true` の場合、`-W` フラグを付けてActivityが完全に起動するまでコマンドが待機します。 |
| serial | string | | 複数デバイス接続時のオプションデバイスシリアル。 |

## 例

特定のActivityを開く:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

URLを開く:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

アプリ設定を開く:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

extrasを渡す:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
