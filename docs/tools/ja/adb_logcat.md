# adb_logcat

接続されたAndroidデバイスの生ログを表示します。

## 説明

最近のlogcat出力を取得します。ログレベル、パッケージ名、またはlogcatフィルタ仕様でオプションフィルタリングできます。`packageName` が指定され `strict` が `true` の場合、そのアプリのPIDからのログのみが返されます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| count | number |  | 取得する最近のログ行数 |
| filter | string |  | logcatフィルタ仕様（例: エラーのみ `*:E`、特定タグ `MyTag:D *:S`） |
| serial | string |  | オプションのデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## フィルタ例

| フィルタ | 意味 |
|--------|---------|
| `*:E` | 任意のタグのエラーレベル以上のみ |
| `MyTag:D *:S` | `MyTag` のデバッグ、それ以外はすべてサイレンス |
| `ActivityManager:I *:S` | ActivityManagerの情報のみ |

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "count": 100,
  "filter": "*:E"
}
```
<!-- TOOL_EXAMPLES_END -->
