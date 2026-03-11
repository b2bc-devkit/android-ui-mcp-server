<!-- TODO: translate to Português -->
# adb_install

Install an APK file on the connected Android device.

## Description

Installs the given APK using `adb install`. Supports reinstalling over an existing version (keeping data) and granting all runtime permissions automatically at install time.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| apkPath | string | ✓ | — | Path to the APK file to install |
| reinstall | boolean | | false | Reinstall if already installed (keeps data) |
| grantPermissions | boolean | | false | Grant all runtime permissions during install |
| serial | string | | — | Optional device serial when multiple devices are connected |

## Examples

```json
{ "apkPath": "/path/to/app-debug.apk" }
```

```json
{
  "apkPath": "/path/to/app-debug.apk",
  "reinstall": true,
  "grantPermissions": true
}
```
