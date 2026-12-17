# adb_broadcast_intent

`adb shell am broadcast` 経由でAndroidブロードキャストインテントを送信します。

## 説明

アプリまたはシステム全体にブロードキャストインテントを送信します。システムイベントのトリガー、ブロードキャストレシーバーのテスト、インテント経由で公開された非公開機能の呼び出しに便利です。

文字列、整数、ブール、浮動小数点のextrasをサポートします。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | インテントアクション（例: `android.intent.action.BOOT_COMPLETED`） |
| packageName | string | | — | ブロードキャストを制限するターゲットパッケージ |
| component | string | | — | 明示的コンポーネント（例: `com.example.app/.MyReceiver`） |
| extras | object | | — | キーと値のextras（文字列、数値、ブール値） |
| serial | string | | — | 複数デバイス接続時のターゲットデバイスシリアル |

## 例

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
