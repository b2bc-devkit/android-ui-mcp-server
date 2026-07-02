# adb_app_logs

Androidアプリケーションから包括的でカテゴリ別のログを取得します。

## 説明

複数のソースからログを取得し、カテゴリ別に整理します: Java/Kotlinアプリケーションログ、WebView/React Native/CapacitorのJavaScriptコンソールログ、ネイティブC/C++ NDKログ、システムログ（ActivityManager、PackageManager）、およびクラッシュログ（FATAL EXCEPTIONS、ANR、ネイティブクラッシュ）。

増分ポーリング（`incrementalMode`）をサポートしており、前回の呼び出し以降のログのみを取得できます — 重複エントリなしの継続的モニタリングに便利です。

ログのフィルタリングはパッケージ名から派生したPIDベースのフィルタリングを使用して `adb logcat` で行われ、ターゲットアプリからのログのみが返されます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | アプリケーションのパッケージ名（例: `com.example.myapp`） |
| lines | number | | 200 | カテゴリごとの最大ログ行数 |
| logLevel | string | | `DEBUG` | 最小レベル: `VERBOSE`、`DEBUG`、`INFO`、`WARN`、`ERROR`、`FATAL` |
| includeAppLogs | boolean | | true | Java/Kotlinアプリケーションログを含める |
| includeWebViewLogs | boolean | | true | WebView/React Native JSコンソールログを含める |
| includeNativeLogs | boolean | | true | ネイティブC/C++ NDKログを含める |
| includeSystemLogs | boolean | | true | アプリに関連するシステムログを含める |
| includeCrashLogs | boolean | | true | クラッシュログとスタックトレースを含める |
| since | string | | — | このタイムスタンプ以降のログのみ返す（例: `"MM-DD HH:MM:SS.mmm"`、または `"1h"`、`"30m"`、`"5s"` のような相対指定） |
| incrementalMode | boolean | | false | このパッケージに対する前回のツール呼び出し以降のログのみ返す |
| clearBuffer | boolean | | false | 読み取り前にlogcatバッファをクリアする |
| serial | string | | — | 複数デバイス接続時のターゲットデバイスシリアル |

## 注意

- `includeWebViewLogs` と `includeAppLogs` の両方が有効な場合、WebViewログに重複エントリが含まれる可能性があります。
- `incrementalMode` はMCPサーバーセッションの存続期間中、パッケージごとに最後のポールタイムスタンプをメモリ内で追跡します。
- 一回限りの履歴クエリには `since` を使用し、繰り返しのポーリングループには `incrementalMode` を使用してください。

## 例

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
