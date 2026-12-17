# adb_start_activity

Start an Android Activity via `adb shell am start`.

## Description

Launches an activity using explicit (component) or implicit (action/data) intents. Supports intent extras (string, integer, boolean), intent flags, and waiting until the activity has fully launched.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string |  | Optional intent action (-a) |
| component | string | ✓ | Component name, e.g. 'com.example/.MainActivity' |
| data | string |  | Optional intent data URI (-d) |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
