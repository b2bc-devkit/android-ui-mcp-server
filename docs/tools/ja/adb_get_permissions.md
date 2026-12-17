# adb_get_permissions

パッケージが宣言および要求するすべてのパーミッションと、付与ステータスを一覧表示します。

## 説明

アプリの `AndroidManifest.xml` に宣言されたすべてのパーミッション、それぞれが付与されているか拒否されているか、およびパーミッションの種類（`dangerous`、`normal`、`signature`、または `unknown`）を返します。

logcatのノイズを読まずにパーミッション関連の問題をデバッグするのに便利です。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| package | string | ✓ | パッケージ名（例: `com.example.app`） |
| serial | string |  | デバイスシリアル番号（オプション、省略時は最初のデバイスを使用） |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
