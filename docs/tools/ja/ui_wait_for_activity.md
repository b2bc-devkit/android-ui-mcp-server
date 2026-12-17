# ui_wait_for_activity

特定のAndroid Activityがフォアグラウンドアクティビティになるまで待機します。

## 説明

定期的な間隔でフォアグラウンドアクティビティをポーリングし、期待されるアクティビティ名に一致するかタイムアウトに達するまで待機します。ナビゲーションイベント後に新しい画面を操作する前に待機するのに役立ちます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| activity | string | ✓ | — | 待機するアクティビティ名（例: `com.example.app/.MainActivity` または `.MainActivity` のみ） |
| timeout | number | | 10000 | 最大待機時間（ミリ秒） |
| interval | number | | 500 | ポーリング間隔（ミリ秒） |
| serial | string | | — | 複数デバイス接続時のオプションデバイスシリアル |

## 例

```json
{
  "activity": "com.example.app/.DashboardActivity",
  "timeout": 15000
}
```
