use crate::tools::{McpTool, ToolResult};
use base64::Engine as _;
use serde_json::{json, Value};

pub struct OcrTool;

impl OcrTool {
    pub fn new() -> Self {
        Self
    }
}

/// Capture a full-device screenshot and return it as an `image::DynamicImage`.
fn capture_screenshot(serial: Option<&str>) -> Result<image::DynamicImage, String> {
    use crate::adb::AdbManager;
    let manager = AdbManager::new()?;

    let remote_path = "/sdcard/screenshot.png";
    let capture = manager.shell(serial, &format!("screencap -p {remote_path}"));
    if !capture.success {
        return Err(capture
            .error
            .unwrap_or_else(|| "screencap failed".to_string()));
    }

    let local_tmp = std::env::temp_dir().join(format!("ui_ocr_{}.png", uuid::Uuid::new_v4()));
    let local_tmp_str = local_tmp.to_string_lossy().to_string();
    let pull = manager.pull(serial, remote_path, &local_tmp_str);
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
impl McpTool for OcrTool {
    fn name(&self) -> &str {
        "ui_ocr"
    }

    fn description(&self) -> &str {
        "Perform OCR on a device screenshot (optionally cropped to a region) and return recognized text. NOTE: OCR is not yet implemented in the Rust build; a placeholder is returned."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" },
                "region": {
                    "type": "object",
                    "description": "Optional crop region { x, y, width, height } in device pixels",
                    "properties": {
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "width": { "type": "number" },
                        "height": { "type": "number" }
                    }
                }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        let serial = args.get("serial").and_then(serde_json::Value::as_str);
        let region = args.get("region");

        // Capture the screenshot so we can confirm the device is reachable and
        // report image dimensions, even though OCR itself is not yet wired up.
        let img = match capture_screenshot(serial) {
            Ok(i) => i,
            Err(e) => return ToolResult::err(e),
        };

        let (width, height) = (img.width(), img.height());

        // Optionally crop to the requested region for dimension reporting.
        let mut cropped_width = width;
        let mut cropped_height = height;
        if let Some(region) = region {
            let x = region
                .get("x")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let y = region
                .get("y")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let w = region
                .get("width")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let h = region
                .get("height")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            if w > 0.0 && h > 0.0 {
                let crop_x = (x.max(0.0) as u32).min(width);
                let crop_y = (y.max(0.0) as u32).min(height);
                cropped_width = (w as u32).min(width.saturating_sub(crop_x));
                cropped_height = (h as u32).min(height.saturating_sub(crop_y));
            }
        }

        // Encode the (optionally cropped) screenshot as base64 for the caller.
        let mut buf = Vec::new();
        if let Err(e) = img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png) {
            return ToolResult::err(format!("Failed to encode screenshot PNG: {e}"));
        }
        let base64_data = base64::engine::general_purpose::STANDARD.encode(&buf);

        let mut data = serde_json::Map::new();
        data.insert("text".into(), json!(""));
        data.insert(
            "note".into(),
            json!("OCR not yet implemented in Rust build; screenshot captured and returned for reference. Actual OCR will use tesseract-rs."),
        );
        data.insert("imageWidth".into(), json!(cropped_width));
        data.insert("imageHeight".into(), json!(cropped_height));
        data.insert("screenshotBase64".into(), json!(base64_data));
        data.insert("mimeType".into(), json!("image/png"));
        if let Some(r) = region {
            data.insert("region".into(), json!(r));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        ToolResult {
            success: false,
            error: Some("OCR engine not yet implemented in Rust build".to_string()),
            data,
        }
    }
}
