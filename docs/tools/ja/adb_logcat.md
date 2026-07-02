# adb_logcat

接続されたAndroidデバイスの生ログを表示します。

## 説明

最近のlogcat出力を取得します。ログレベル、パッケージ名、またはlogcatフィルタ仕様でオプションフィルタリングできます。`packageName` が指定され `strict` が `true` の場合、そのアプリのPIDからのログのみが返されます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| lines | number | | 100 | 取得する最近のログ行数 |
| filter | string | | — | logcatフィルタ仕様（例: エラーのみ `*:E`、特定タグ `MyTag:D *:S`） |
| packageName | string | | — | 特定のアプリパッケージのログをフィルタ |
| strict | boolean | | false | `true` かつ `packageName` 設定時、アプリのPID専用でフィルタ |
| serial | string | | — | オプションのデバイスシリアル |

## フィルタ例

| フィルタ | 意味 |
|--------|---------|
| `*:E` | 任意のタグのエラーレベル以上のみ |
| `MyTag:D *:S` | `MyTag` のデバッグ、それ以外はすべてサイレンス |
| `ActivityManager:I *:S` | ActivityManagerの情報のみ |

## 例

```json
{ "lines": 200, "filter": "*:E" }
```

```json
{
  "packageName": "com.example.app",
  "strict": true,
  "lines": 500
}
```
