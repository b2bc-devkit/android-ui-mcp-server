# pw_health_check

Check WebView and page responsiveness health.

## Description

Evaluates a lightweight health probe in the WebView that checks page loaded state, React presence, DOM readiness, title, and URL. Measures round-trip response time. Useful for diagnosing whether the WebView is responsive before running other `pw_*` tools.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Reports `pageLoaded`, `hasReact`, `domReady`, `title`, `url`, and `lastResponseMs`
- Use to diagnose why `pw_*` tools time out

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
