# pw_wait_for_text_change

Wait until element text matches contains/notContains conditions.

## Description

Polls an element's text content in a WebView at configurable intervals until a condition is met: either until the text contains a specific string (`containsText`) or until the text no longer contains a specific string (`notContainsText`). Both conditions can be combined. Polling continues until the timeout expires.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| selector | string | | body | Target selector to observe text from |
| containsText | string | | — | Wait until text includes this string |
| notContainsText | string | | — | Wait until text no longer includes this string |
| timeoutMs | number | yes | — | Maximum waiting time in milliseconds |
| pollIntervalMs | number | | 3000 | Polling interval in milliseconds |
| packageName | string | | — | Optional package name for explicit WebView selection |

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- At least one of `containsText` or `notContainsText` should be provided
- Both conditions can be combined — polling stops when both are satisfied
- Returns `matched: false` (with `success: true`) if the timeout expires without a match

## Examples

```json
{
  "selector": ".status",
  "containsText": "Ready",
  "timeoutMs": 30000
}
```

```json
{
  "selector": "#modal",
  "notContainsText": "Loading",
  "timeoutMs": 60000,
  "pollIntervalMs": 1000
}
```
