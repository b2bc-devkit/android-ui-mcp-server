<!-- TODO: translate to Português -->
# adb_broadcastIntent

Send an Android broadcast intent via `adb shell am broadcast`.

## Description

Sends a broadcast intent to an app or the entire system. Useful for triggering system events, testing broadcast receivers, or invoking hidden functionality exposed via intents.

Supports string, integer, boolean, and float extras.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | Intent action, e.g. `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | Target package to restrict the broadcast |
| component | string | | — | Explicit component, e.g. `com.example.app/.MyReceiver` |
| extras | object | | — | Key-value extras (strings, numbers, booleans) |
| serial | string | | — | Target device serial when multiple devices are connected |

## Examples

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
