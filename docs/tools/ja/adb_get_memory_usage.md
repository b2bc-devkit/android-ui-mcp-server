# adb_get_memory_usage

Androidアプリのメモリ使用量統計を取得します。

## 説明

ネイティブヒープ、Dalvikヒープ、グラフィックス、スタック、合計メモリを含むPSS（Proportional Set Size）の内訳を返します。すべての値はキロバイト単位です。

内部で `adb shell dumpsys meminfo <packageName>` を使用します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| package | string | ✓ | アプリのパッケージ名（例: `com.example.myapp`） |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
