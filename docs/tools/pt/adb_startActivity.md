<!-- TODO: translate to Português -->
# adb_startActivity

Start an Android Activity via `adb shell am start`.

## Description

Launches an activity using explicit (component) or implicit (action/data) intents. Supports intent extras (string, integer, boolean), intent flags, and waiting until the activity has fully launched.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| packageName | string | (or action) | App package name, e.g. `com.example.myapp`. Required unless `action` is set. |
| activity | string | | Activity class name, e.g. `.MainActivity` or `com.example.app.MainActivity`. Combined with `packageName` to form the component. |
| action | string | | Intent action, e.g. `android.intent.action.VIEW`. Use alone or alongside `packageName`/`activity`. |
| data | string | | Intent data URI, e.g. `https://example.com` or `package:com.example.app`. |
| extras | object | | Key-value pairs to pass as string extras. Numbers are passed as `--ei`, booleans as `--ez`. |
| flags | string | | Intent flags as hex, e.g. `0x10000000` (FLAG_ACTIVITY_NEW_TASK). |
| waitForLaunch | boolean | | If `true`, include `-W` flag so the command waits until the activity has fully launched. |
| serial | string | | Optional device serial when multiple devices are connected. |

## Examples

Open a specific activity:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

Open a URL:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

Open app settings:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

Pass extras:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
