//! `ui_webview` tool — low-level WebView control via CDP.
//!
//! Mirrors `src/tools/ui/WebviewTool.ts`. Dispatches the requested command to
//! the shared `WebViewSession` (which owns the `PlaywrightController`). Commands:
//! list, connect, disconnect, querySelector, click, type, evaluate, getText,
//! findByText, screenshot, getSource, navigate, getConsoleLog, clearConsoleLog.

#![allow(
    clippy::significant_drop_tightening,
    clippy::match_overlapping_arm,
    clippy::ignored_unit_patterns,
    reason = "CDP command dispatch arms intentionally overlap and lock guards are held deliberately"
)]

use crate::tools::pw::helpers::{lock_session, opt_str, require_str};
use crate::tools::{McpTool, ToolResult};
use crate::webview::WebViewSession;
use serde_json::{Value, json};

pub(super) struct WebviewTool;

impl WebviewTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WebviewTool {
    fn name(&self) -> &str {
        "ui_webview"
    }

    fn description(&self) -> &str {
        "Interact with Android WebView content using Chrome DevTools Protocol. \
         Commands: list, connect, disconnect, querySelector, click, type, \
         evaluate, getText, findByText, screenshot, getSource, navigate, \
         getConsoleLog, clearConsoleLog."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "description": "WebView command to execute",
                    "enum": [
                        "list", "connect", "disconnect",
                        "querySelector", "click", "type",
                        "evaluate", "getText", "findByText",
                        "screenshot", "getSource", "navigate",
                        "getConsoleLog", "clearConsoleLog"
                    ]
                },
                "packageName": {
                    "type": "string",
                    "description": "Package name for the connect command (optional — first available WebView is used if omitted)"
                },
                "selector": {
                    "type": "string",
                    "description": "CSS selector for querySelector/click commands"
                },
                "text": {
                    "type": "string",
                    "description": "Text for type/findByText commands"
                },
                "script": {
                    "type": "string",
                    "description": "JavaScript code for the evaluate command"
                },
                "url": {
                    "type": "string",
                    "description": "URL for the navigate command"
                },
                "limit": {
                    "type": "number",
                    "description": "Number of recent log lines to return for getConsoleLog (default 100)"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["command"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_webview] called with args: {args:?}");
        let command = match require_str(args, "command") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[ui_webview] error: {e:?}");
                return e;
            }
        };
        let serial = opt_str(args, "serial");

        match command {
            // --- Connection lifecycle ---
            "list" => cmd_list(serial),
            "connect" => {
                let package = opt_str(args, "packageName");
                cmd_connect(serial, package).await
            }
            "disconnect" => cmd_disconnect().await,

            // --- Element queries ---
            "querySelector" => {
                let selector = match require_str(args, "selector") {
                    Ok(v) => v,
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.query_selector(selector).await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(value) => ok_result(value),
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }

            // --- Interaction ---
            "click" => {
                let selector = match require_str(args, "selector") {
                    Ok(v) => v,
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.click(selector).await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(_) => ok_result(json!({ "clicked": selector })),
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }
            "type" => {
                let selector = match require_str(args, "selector") {
                    Ok(v) => v,
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                let text = match require_str(args, "text") {
                    Ok(v) => v,
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.fill(selector, text).await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(_) => ok_result(json!({ "typed": text, "selector": selector })),
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }

            // --- JavaScript evaluation ---
            "evaluate" => {
                let script = match require_str(args, "script") {
                    Ok(v) => v,
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.eval(script).await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(value) => ok_result(value),
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }

            // --- Text extraction ---
            "getText" => {
                // Documented as "get all text content from the page" — the
                // selector is optional and defaults to the whole body.
                let selector = args
                    .get("selector")
                    .and_then(serde_json::Value::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("body");
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.get_text(selector).await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(text) => ok_result(json!(text)),
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }
            "findByText" => {
                let text = match require_str(args, "text") {
                    Ok(v) => v,
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                let expr = format!(
                    "(function() {{ const xp = '//*[contains(normalize-space(.), ' + JSON.stringify({text:?}) + ')]'; const r = document.evaluate(xp, document, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null); const out = []; for (let i = 0; i < r.snapshotLength; i++) {{ const el = r.snapshotItem(i); out.push({{ tag: el.tagName.toLowerCase(), text: (el.textContent || '').trim().slice(0, 200) }}); }} return JSON.stringify(out); }})()"
                );
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.eval(&expr).await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(result) => {
                        let value = result.get("value").and_then(|v| v.as_str()).unwrap_or("[]");
                        let parsed: Value =
                            serde_json::from_str(value).unwrap_or(Value::Array(vec![]));
                        ok_result(parsed)
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }

            // --- Page inspection ---
            "screenshot" => {
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.capture_screenshot().await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(base64) => {
                        let mut data = serde_json::Map::new();
                        data.insert("success".into(), json!(true));
                        data.insert("base64".into(), json!(base64));
                        data.insert("mimeType".into(), json!("image/png"));
                        log::trace!("[ui_webview] screenshot captured");
                        ToolResult::ok(data)
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }
            "getSource" => {
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session
                            .controller
                            .eval("document.documentElement.outerHTML")
                            .await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(val) => {
                        let value = val.get("value").cloned().unwrap_or(Value::Null);
                        ok_result(value)
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }
            "navigate" => {
                let url = match require_str(args, "url") {
                    Ok(v) => v,
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                let expr = format!("window.location.href = {url:?}");
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.eval(&expr).await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(_) => ok_result(json!({ "navigated": url })),
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }

            // --- Console logs ---
            "getConsoleLog" => {
                let limit = args
                    .get("limit")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(100);
                let limit = usize::try_from(limit).unwrap_or(100);
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.get_console_log().await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(value) => {
                        // Apply limit — return only the last `limit` log entries.
                        ok_result(value.as_array().map_or_else(
                            || value.clone(),
                            |arr| {
                                let start = arr.len().saturating_sub(limit);
                                json!(arr[start..])
                            },
                        ))
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }
            "clearConsoleLog" => {
                let result = match lock_session().await {
                    Ok(mut guard) => {
                        let session = guard.as_mut().expect("session guard checked");
                        session.controller.clear_console_log().await
                    }
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        return e;
                    }
                };
                match result {
                    Ok(_) => ok_result(json!({ "cleared": true })),
                    Err(e) => {
                        log::error!("[ui_webview] error: {e:?}");
                        ToolResult::err(e)
                    }
                }
            }

            other => ToolResult::err(format!("Unknown ui_webview command: '{other}'")),
        }
    }
}

/// Build a successful `ToolResult` with the given result value.
fn ok_result(result: Value) -> ToolResult {
    let mut data = serde_json::Map::new();
    data.insert("success".into(), json!(true));
    data.insert("result".into(), result);
    log::trace!("[ui_webview] completed successfully");
    ToolResult::ok(data)
}

/// `list` command — enumerate debuggable WebViews on the device.
fn cmd_list(serial: Option<&str>) -> ToolResult {
    match WebViewSession::list_webviews(serial) {
        Ok(webviews) => {
            let arr: Vec<Value> = webviews
                .iter()
                .map(|wv| {
                    json!({
                        "packageName": wv.package_name,
                        "socketName": wv.socket_name,
                        "pid": wv.pid,
                    })
                })
                .collect();
            let mut data = serde_json::Map::new();
            data.insert("success".into(), json!(true));
            data.insert("webviews".into(), Value::Array(arr));
            log::trace!("[ui_webview] completed successfully");
            ToolResult::ok(data)
        }
        Err(e) => {
            log::error!("[ui_webview] error: {e:?}");
            ToolResult::err(e)
        }
    }
}

/// `connect` command — connect to a WebView (optionally by package name).
async fn cmd_connect(serial: Option<&str>, package: Option<&str>) -> ToolResult {
    match WebViewSession::connect(serial, package).await {
        Ok(connected_package) => {
            let mut data = serde_json::Map::new();
            data.insert("success".into(), json!(true));
            data.insert("connectedPackage".into(), json!(connected_package));
            data.insert(
                "message".into(),
                json!(format!("Connected to WebView: {connected_package}")),
            );
            log::trace!("[ui_webview] completed successfully");
            ToolResult::ok(data)
        }
        Err(e) => {
            log::error!("[ui_webview] error: {e:?}");
            ToolResult::err(e)
        }
    }
}

/// `disconnect` command — tear down the current WebView session.
async fn cmd_disconnect() -> ToolResult {
    match WebViewSession::disconnect().await {
        Ok(_) => {
            let mut data = serde_json::Map::new();
            data.insert("success".into(), json!(true));
            data.insert("message".into(), json!("Disconnected from WebView"));
            log::trace!("[ui_webview] completed successfully");
            ToolResult::ok(data)
        }
        Err(e) => {
            log::error!("[ui_webview] error: {e:?}");
            ToolResult::err(e)
        }
    }
}
