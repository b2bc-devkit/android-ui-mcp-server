# adb_app_logs

Androidアプリケーションから包括的でカテゴリ別のログを取得します。

## 説明

複数のソースからログを取得し、カテゴリ別に整理します: Java/Kotlinアプリケーションログ、WebView/React Native/CapacitorのJavaScriptコンソールログ、ネイティブC/C++ NDKログ、システムログ（ActivityManager、PackageManager）、およびクラッシュログ（FATAL EXCEPTIONS、ANR、ネイティブクラッシュ）。

増分ポーリング（`incrementalMode`）をサポートしており、前回の呼び出し以降のログのみを取得できます — 重複エントリなしの継続的モニタリングに便利です。

ログのフィルタリングはパッケージ名から派生したPIDベースのフィルタリングを使用して `adb logcat` で行われ、ターゲットアプリからのログのみが返されます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| count | number |  | カテゴリごとの最大ログ行数 |
| package | string | ✓ | アプリケーションのパッケージ名（例: `com.example.myapp`） |
| serial | string |  | 複数デバイス接続時のターゲットデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意

- `includeWebViewLogs` と `includeAppLogs` の両方が有効な場合、WebViewログに重複エントリが含まれる可能性があります。
- `incrementalMode` はMCPサーバーセッションの存続期間中、パッケージごとに最後のポールタイムスタンプをメモリ内で追跡します。
- 一回限りの履歴クエリには `since` を使用し、繰り返しのポーリングループには `incrementalMode` を使用してください。

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
