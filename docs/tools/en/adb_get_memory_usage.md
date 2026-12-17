# adb_get_memory_usage

Get memory usage statistics for an Android app.

## Description

Returns PSS (Proportional Set Size) breakdown including native heap, Dalvik heap, graphics, stack, and total memory. All values are in kilobytes.

Uses `adb shell dumpsys meminfo <packageName>` under the hood.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Package name to inspect |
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
