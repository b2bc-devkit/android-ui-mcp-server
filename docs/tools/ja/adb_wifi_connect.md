# adb_wifi_connect

ADB WiFi経由でAndroidデバイスに接続します。

## 説明

ネットワーク経由でデバイスにADB接続を確立します。デバイスの開発者オプションで**ワイヤレス デバッグ**（Android 11+）または**ADB over WiFi**が有効になっている必要があります。

`ip` または `host` は相互に代用可能です。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| host | string | ✓ | デバイスのホスト名またはIPアドレス。`ip` のエイリアス。 |
| port | number | ✓ | デバイスのADBポート |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
