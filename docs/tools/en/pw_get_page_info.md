# pw_get_page_info

Get the current URL and title of the connected WebView page.

## Description

Unlike `pw_eval`, this tool does NOT require JavaScript eval and works even when Content-Security-Policy (CSP) blocks `unsafe-eval`. It uses the CDP `Page.getNavigationHistory` command, which is a privileged DevTools call. Also reports `cspBlocking`, which indicates whether the page is using a CSP that would prevent `pw_*` eval-based tools from working.

Useful for:
- Detecting the current URL in a SPA (single-page app) that uses hash or history routing
- Getting the page title without executing JavaScript
- Diagnosing why `pw_*` tools time out (CSP blocking)

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Device serial number (optional — uses default device if omitted) |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Requires an active WebView connection (use `ui_webview connect` or any `pw_*` tool first)
- Does not execute JavaScript — works even under strict CSP
- Reports `url`, `title`, and `cspBlocking`

## Examples

```json
{}
```
