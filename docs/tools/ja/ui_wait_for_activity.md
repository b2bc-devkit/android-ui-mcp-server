# ui_wait_for_activity

特定のAndroid Activityがフォアグラウンドアクティビティになるまで待機します。

## 説明

定期的な間隔でフォアグラウンドアクティビティをポーリングし、期待されるアクティビティ名に一致するかタイムアウトに達するまで待機します。ナビゲーションイベント後に新しい画面を操作する前に待機するのに役立ちます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| activity | string | ✓ | 待機するアクティビティ名（例: `com.example.app/.MainActivity` または `.MainActivity` のみ） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| timeoutMs | number |  | 最大待機時間（ミリ秒） |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
