# ui_launch_app

パッケージ名でAndroidデバイス上のアプリを起動します。

## 説明

パッケージマネージャを使用して、指定されたアプリのメインランチャーアクティビティを検索して起動します。ホーム画面でアプリアイコンをタップするのと同等です。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| package | string | ✓ | 起動するアプリのパッケージ名（例: `com.example.myapp`） |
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
