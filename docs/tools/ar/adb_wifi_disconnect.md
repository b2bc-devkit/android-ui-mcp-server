# adb_wifi_disconnect

قطع الاتصال بجهاز ADB WiFi.

## الوصف

يقطع اتصال ADB WiFi نشط. إذا لم يتم توفير IP، يقطع الاتصال بجميع أجهزة WiFi المتصلة.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| host | string | ✓ | عنوان IP لقطع الاتصال منه. احذف لقطع الاتصال بجميع أجهزة WiFi. |
| port | number | ✓ | منفذ ADB |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
