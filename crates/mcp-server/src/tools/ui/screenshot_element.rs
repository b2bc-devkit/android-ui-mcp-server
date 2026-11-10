use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use crate::ui::xml_parser::find_by_xpath;
use base64::Engine as _;
use serde_json::{Value, json};

pub(super) struct ScreenshotElementTool;

impl ScreenshotElementTool {
    pub(super) fn new() -> Self {
        Self
    }
}

/// Remote path for the `screencap -p` artifact. Fixed so fake-ADB
/// `seed_file` can serve pull bytes deterministically in tests; the file
/// is removed right after the pull.
fn remote_screenshot_path() -> String {
    "/sdcard/mcp_ui_element_shot.png".to_string()
}

/// Capture a full-device screenshot and return it as an `image::DynamicImage`.
fn capture_screenshot(serial: Option<&str>) -> Result<image::DynamicImage, String> {
    use crate::adb::AdbManager;
    if let Some(bytes) = crate::ui::uia2_server::servers().screenshot(serial)
        && let Ok(img) = image::load_from_memory(&bytes)
    {
        return Ok(img);
    }
    let manager = AdbManager::new()?;

    let remote_path = remote_screenshot_path();
    let capture = manager.shell(serial, &format!("screencap -p {remote_path}"));
    if !capture.success {
        return Err(capture
            .error
            .unwrap_or_else(|| "screencap failed".to_string()));
    }

    let local_tmp =
        std::env::temp_dir().join(format!("ui_screenshot_{}.png", uuid::Uuid::new_v4()));
    let local_tmp_str = local_tmp.to_string_lossy().to_string();
    let pull = manager.pull(serial, &remote_path, &local_tmp_str);
    if !pull.success {
        let _ = manager.shell(serial, &format!("rm -f {remote_path}"));
        return Err(pull.error.unwrap_or_else(|| "pull failed".to_string()));
    }

    let bytes = std::fs::read(&local_tmp).map_err(|e| format!("Failed to read screenshot: {e}"))?;
    let _ = std::fs::remove_file(&local_tmp);
    let _ = manager.shell(serial, &format!("rm -f {remote_path}"));

    image::load_from_memory(&bytes).map_err(|e| format!("Failed to decode screenshot: {e}"))
}

#[async_trait::async_trait]
impl McpTool for ScreenshotElementTool {
    fn name(&self) -> &str {
        "ui_screenshot_element"
    }

    fn description(&self) -> &str {
        "Capture a screenshot cropped to the bounds of an element identified by XPath. Returns base64-encoded PNG."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "xpath": { "type": "string", "description": "XPath-like selector of the element to crop to" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["xpath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_screenshot_element] called with args: {args:?}");
        let xpath = args
            .get("xpath")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if xpath.is_empty() {
            log::error!("[ui_screenshot_element] xpath is required");
            return ToolResult::err("xpath is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_screenshot_element] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let root = match bridge.dump_ui(serial) {
            Ok(r) => r,
            Err(e) => {
                log::error!("[ui_screenshot_element] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let matches = find_by_xpath(&root, xpath);
        let Some(node) = matches.into_iter().next() else {
            log::error!("[ui_screenshot_element] Element not found: {xpath}");
            return ToolResult::err(format!("Element not found: {xpath}"));
        };

        let Some((x1, y1, x2, y2)) = node.bounds() else {
            log::error!("[ui_screenshot_element] Element found but has no bounds");
            return ToolResult::err("Element found but has no bounds");
        };

        let img = match capture_screenshot(serial) {
            Ok(i) => i,
            Err(e) => {
                log::error!("[ui_screenshot_element] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let crop_x = x1.max(0).cast_unsigned().min(img.width());
        let crop_y = y1.max(0).cast_unsigned().min(img.height());
        let crop_w = x2
            .saturating_sub(x1)
            .max(0)
            .cast_unsigned()
            .min(img.width().saturating_sub(crop_x));
        let crop_h = y2
            .saturating_sub(y1)
            .max(0)
            .cast_unsigned()
            .min(img.height().saturating_sub(crop_y));

        if crop_w == 0 || crop_h == 0 {
            log::error!("[ui_screenshot_element] Element bounds result in an empty crop region");
            return ToolResult::err("Element bounds result in an empty crop region");
        }

        let cropped = img.crop_imm(crop_x, crop_y, crop_w, crop_h);
        let mut buf = Vec::new();
        if let Err(e) =
            cropped.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        {
            log::error!("[ui_screenshot_element] Failed to encode cropped PNG: {e}");
            return ToolResult::err(format!("Failed to encode cropped PNG: {e}"));
        }
        let base64_data = base64::engine::general_purpose::STANDARD.encode(&buf);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(true));
        data.insert("base64".into(), json!(base64_data));
        data.insert("mimeType".into(), json!("image/png"));
        data.insert("bounds".into(), json!([[x1, y1], [x2, y2]]));
        data.insert("width".into(), json!(crop_w));
        data.insert("height".into(), json!(crop_h));
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        log::trace!("[ui_screenshot_element] completed successfully");
        ToolResult::ok(data)
    }
}
