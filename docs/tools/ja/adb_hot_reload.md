# adb_hot_reload

アプリデータとパーミッションを保持したまま、リビルドしたAPKをホットリロードします。

## 説明

既存のインストールの上に新しいAPKをインストールし（アプリデータとパーミッションを保持）、アプリを停止して再起動します。完全な再インストールより速く、ユーザーデータの喪失やパーミッションの再付与を回避できます。

このツールはMCPサーバーセッションの存続期間中、最後に使用した `apkPath` と `packageName` をメモリ内にキャッシュします。同じセッション内での繰り返し呼び出しでは両方を省略でき、キャッシュされた値が再利用されます — 最初の呼び出し後に引数なしで `adb_hot_reload` を呼び出すだけです。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| apkPath | string |  | Local path to the rebuilt APK. Optional after the first call — the last used path per package is cached for the server session |
| package | string |  | アプリのパッケージ名。初回呼び出し時に必須。以降の呼び出しではキャッシュされます。 |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 注意

- アプリがまだインストールされていない場合、ツールは新規インストールにフォールバックします。
- キャッシュは現在のMCPサーバーセッション中のみ有効です。リセットするにはサーバーを再起動してください。

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
