<!-- TODO: translate to Português -->
# adb_uninstall

Uninstall an application from the connected Android device.

## Description

Removes the specified app from the device using `adb uninstall`. Optionally keeps the app's data and cache directories after uninstallation.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Package name of the app to uninstall, e.g. `com.example.app` |
| keepData | boolean | | false | Keep the app data and cache directories after uninstall |
| serial | string | | — | Optional device serial when multiple devices are connected |

## Examples

```json
{ "packageName": "com.example.app" }
```

```json
{ "packageName": "com.example.app", "keepData": true }
```
