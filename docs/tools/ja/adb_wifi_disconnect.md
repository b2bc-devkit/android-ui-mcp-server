# adb_wifi_disconnect

ADB WiFiデバイスから切断します。

## 説明

アクティブなADB WiFi接続を切断します。IPが指定されていない場合、接続済みのすべてのWiFiデバイスから切断します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| host | string | ✓ | 切断するIPアドレス。省略するとすべてのWiFiデバイスから切断。 |
| port | number | ✓ | ADBポート |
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
