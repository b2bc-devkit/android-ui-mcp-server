use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct PlayActionsTool;

impl PlayActionsTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PlayActionsTool {
    fn name(&self) -> &str {
        "ui_play_actions"
    }

    fn description(&self) -> &str {
        "Play a sequence of UI actions sequentially. Each action has a `type` (click, swipe, input, wait) plus type-specific parameters."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "actions": {
                    "type": "array",
                    "description": "Array of actions to execute sequentially",
                    "items": {
                        "type": "object",
                        "properties": {
                            "type": { "type": "string", "enum": ["click", "swipe", "input", "wait"], "description": "Action type" },
                            "xpath": { "type": "string", "description": "click: XPath of element to click" },
                            "x": { "type": "number", "description": "click/swipe: coordinate" },
                            "y": { "type": "number", "description": "click/swipe: coordinate" },
                            "x1": { "type": "number", "description": "swipe: start x" },
                            "y1": { "type": "number", "description": "swipe: start y" },
                            "x2": { "type": "number", "description": "swipe: end x" },
                            "y2": { "type": "number", "description": "swipe: end y" },
                            "durationMs": { "type": "number", "description": "swipe/wait: duration in ms" },
                            "text": { "type": "string", "description": "input: text to type" }
                        },
                        "required": ["type"]
                    }
                },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["actions"]
        })
    }

    #[expect(
        clippy::option_if_let_else,
        reason = "if-let-else is clearer than map_or_else for the multi-statement fallback"
    )]
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "f64->i32 coordinate casts are safe: values verified finite and within i32 range in the guard"
    )]
    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_play_actions] called with args: {args:?}");
        let Some(actions) = args.get("actions").and_then(serde_json::Value::as_array) else {
            log::error!("[ui_play_actions] actions must be an array");
            return ToolResult::err("actions must be an array");
        };
        if actions.is_empty() {
            log::error!("[ui_play_actions] actions array is empty");
            return ToolResult::err("actions array is empty");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_play_actions] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let mut results: Vec<Value> = Vec::new();
        let mut all_success = true;

        for (i, action) in actions.iter().enumerate() {
            let action_type = action
                .get("type")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            let entry = match action_type {
                "click" => {
                    let xpath = action.get("xpath").and_then(serde_json::Value::as_str);
                    if let Some(xpath) = xpath {
                        let r = bridge.click_by_xpath(serial, xpath);
                        json!({ "index": i, "type": "click", "xpath": xpath, "success": r.success, "error": r.error })
                    } else {
                        let x_val = action.get("x").and_then(serde_json::Value::as_f64);
                        let y_val = action.get("y").and_then(serde_json::Value::as_f64);
                        match (x_val, y_val) {
                            (Some(cx), Some(cy))
                                if cx.is_finite()
                                    && cy.is_finite()
                                    && cx <= f64::from(i32::MAX)
                                    && cy <= f64::from(i32::MAX)
                                    && cx >= f64::from(i32::MIN)
                                    && cy >= f64::from(i32::MIN) =>
                            {
                                let r = bridge.tap(serial, cx as i32, cy as i32);
                                json!({ "index": i, "type": "click", "x": x_val, "y": y_val, "success": r.success, "error": r.error })
                            }
                            (Some(_), Some(_)) => {
                                json!({ "index": i, "type": "click", "success": false, "error": "x/y must be finite and within i32 range" })
                            }
                            _ => {
                                json!({ "index": i, "type": "click", "success": false, "error": "click requires xpath or x/y" })
                            }
                        }
                    }
                }
                "swipe" => {
                    let x1_val = action.get("x1").and_then(serde_json::Value::as_f64);
                    let y1_val = action.get("y1").and_then(serde_json::Value::as_f64);
                    let x2_val = action.get("x2").and_then(serde_json::Value::as_f64);
                    let y2_val = action.get("y2").and_then(serde_json::Value::as_f64);
                    let duration_ms = action
                        .get("durationMs")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(300)
                        .min(u32::MAX as u64)
                        .try_into()
                        .unwrap_or(300);
                    match (x1_val, y1_val, x2_val, y2_val) {
                        (Some(px1), Some(py1), Some(px2), Some(py2))
                            if [px1, py1, px2, py2].iter().all(|v| {
                                v.is_finite()
                                    && *v <= f64::from(i32::MAX)
                                    && *v >= f64::from(i32::MIN)
                            }) =>
                        {
                            let r = bridge.swipe(
                                serial,
                                px1 as i32,
                                py1 as i32,
                                px2 as i32,
                                py2 as i32,
                                duration_ms,
                            );
                            json!({ "index": i, "type": "swipe", "success": r.success, "error": r.error })
                        }
                        (Some(_), Some(_), Some(_), Some(_)) => {
                            json!({ "index": i, "type": "swipe", "success": false, "error": "swipe coordinates must be finite and within i32 range" })
                        }
                        _ => {
                            json!({ "index": i, "type": "swipe", "success": false, "error": "swipe requires x1,y1,x2,y2" })
                        }
                    }
                }
                "input" => {
                    let text = action
                        .get("text")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("");
                    if text.is_empty() {
                        json!({ "index": i, "type": "input", "success": false, "error": "input requires text" })
                    } else {
                        let r = bridge.input_text(serial, text);
                        json!({ "index": i, "type": "input", "success": r.success, "error": r.error })
                    }
                }
                "wait" => {
                    let ms = action
                        .get("durationMs")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(500)
                        .min(300_000); // Cap at 5 minutes to prevent resource exhaustion
                    tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
                    json!({ "index": i, "type": "wait", "durationMs": ms, "success": true })
                }
                other => {
                    json!({ "index": i, "type": other, "success": false, "error": format!("Unknown action type: {other}") })
                }
            };

            if entry.get("success").and_then(serde_json::Value::as_bool) == Some(false) {
                all_success = false;
            }
            results.push(entry);
        }

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(all_success));
        data.insert("actionCount".into(), json!(actions.len()));
        data.insert("results".into(), json!(results));
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if all_success {
            log::trace!("[ui_play_actions] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_play_actions] command failed: one or more actions failed");
            ToolResult {
                success: false,
                error: Some("One or more actions failed".to_string()),
                data,

                ..Default::default()
            }
        }
    }
}
