# adb_broadcast_intent

Send an Android broadcast intent via `adb shell am broadcast`.

## Description

Sends a broadcast intent to an app or the entire system. Useful for triggering system events, testing broadcast receivers, or invoking hidden functionality exposed via intents.

Supports string, integer, boolean, and float extras.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | Intent action to broadcast (e.g. 'com.example.MY_ACTION') |
| extra | string |  | Optional string extra in the form 'key=value' (passed via --es) |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
