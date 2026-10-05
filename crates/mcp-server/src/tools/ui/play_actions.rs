use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub struct PlayActionsTool;

impl PlayActionsTool {
    pub fn new() -> Self {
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

    #[allow(clippy::many_single_char_names, clippy::option_if_let_else)]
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
                        let x = action.get("x").and_then(serde_json::Value::as_f64);
                        let y = action.get("y").and_then(serde_json::Value::as_f64);
                        match (x, y) {
                            (Some(x), Some(y))
                                if x.is_finite()
                                    && y.is_finite()
                                    && x <= i32::MAX as f64
                                    && y <= i32::MAX as f64
                                    && x >= i32::MIN as f64
                                    && y >= i32::MIN as f64 =>
                            {
                                let r = bridge.tap(serial, x as i32, y as i32);
                                json!({ "index": i, "type": "click", "x": x, "y": y, "success": r.success, "error": r.error })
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
                    let x1 = action.get("x1").and_then(serde_json::Value::as_f64);
                    let y1 = action.get("y1").and_then(serde_json::Value::as_f64);
                    let x2 = action.get("x2").and_then(serde_json::Value::as_f64);
                    let y2 = action.get("y2").and_then(serde_json::Value::as_f64);
                    let duration = action
                        .get("durationMs")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(300)
                        .min(u32::MAX as u64) as u32;
                    match (x1, y1, x2, y2) {
                        (Some(a), Some(b), Some(c), Some(d))
                            if [a, b, c, d].iter().all(|v| {
                                v.is_finite() && *v <= i32::MAX as f64 && *v >= i32::MIN as f64
                            }) =>
                        {
                            let r = bridge
                                .swipe(serial, a as i32, b as i32, c as i32, d as i32, duration);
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
