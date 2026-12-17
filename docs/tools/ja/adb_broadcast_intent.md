# adb_broadcast_intent

`adb shell am broadcast` 経由でAndroidブロードキャストインテントを送信します。

## 説明

アプリまたはシステム全体にブロードキャストインテントを送信します。システムイベントのトリガー、ブロードキャストレシーバーのテスト、インテント経由で公開された非公開機能の呼び出しに便利です。

文字列、整数、ブール、浮動小数点のextrasをサポートします。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| action | string | ✓ | インテントアクション（例: `android.intent.action.BOOT_COMPLETED`） |
| extra | string |  | 'key=value' 形式のオプションの文字列エクストラ（--es で渡されます） |
| serial | string |  | 複数デバイス接続時のターゲットデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
