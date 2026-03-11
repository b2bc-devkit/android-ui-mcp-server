<!-- TODO: translate to Português -->
# ui_launchApp

Launch an app on the Android device by package name.

## Description

Starts the given app using the package manager to find and launch its main launcher activity. Equivalent to tapping the app icon on the home screen.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Package name of the app to launch, e.g. `com.example.myapp` |
| serial | string | | Optional device serial when multiple devices are connected |

## Examples

```json
{ "packageName": "com.example.myapp" }
```
