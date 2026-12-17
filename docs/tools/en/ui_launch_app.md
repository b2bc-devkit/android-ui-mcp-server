# ui_launch_app

Launch an app on the Android device by package name.

## Description

Starts the given app using the package manager to find and launch its main launcher activity. Equivalent to tapping the app icon on the home screen.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Package name of the app to launch (e.g. com.example.app) |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
