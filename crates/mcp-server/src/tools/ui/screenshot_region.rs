use crate::tools::{McpTool, ToolResult};
use base64::Engine as _;
use serde_json::{Value, json};

pub(super) struct ScreenshotRegionTool;

impl ScreenshotRegionTool {
    pub(super) fn new() -> Self {
        Self
    }
}

/// Remote path for the `screencap -p` artifact. Fixed so fake-ADB
/// `seed_file` can serve pull bytes deterministically in tests; the file
/// is removed right after the pull.
fn remote_screenshot_path() -> String {
    "/sdcard/mcp_ui_region_shot.png".to_string()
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
impl McpTool for ScreenshotRegionTool {
    fn name(&self) -> &str {
        "ui_screenshot_region"
    }

    fn description(&self) -> &str {
        "Capture a screenshot cropped to a rectangular region (x, y, width, height) in device pixels. Returns base64-encoded PNG."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "x": { "type": "number", "description": "Region top-left x coordinate" },
                "y": { "type": "number", "description": "Region top-left y coordinate" },
                "width": { "type": "number", "description": "Region width in pixels" },
                "height": { "type": "number", "description": "Region height in pixels" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["x", "y", "width", "height"]
        })
    }

    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "f64 region args -> u32 pixels; values clamped to >=0 and bounded by u32::MAX then screen dims"
    )]
    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_screenshot_region] called with args: {args:?}");
        let x = args.get("x").and_then(serde_json::Value::as_f64);
        let y = args.get("y").and_then(serde_json::Value::as_f64);
        let width = args.get("width").and_then(serde_json::Value::as_f64);
        let height = args.get("height").and_then(serde_json::Value::as_f64);
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let (Some(x), Some(y), Some(width), Some(height)) = (x, y, width, height) else {
            log::error!("[ui_screenshot_region] x, y, width, height are required");
            return ToolResult::err("x, y, width, height are required");
        };
        if width <= 0.0 || height <= 0.0 {
            log::error!("[ui_screenshot_region] width and height must be positive");
            return ToolResult::err("width and height must be positive");
        }
        if !x.is_finite() || !y.is_finite() || !width.is_finite() || !height.is_finite() {
            log::error!("[ui_screenshot_region] x, y, width, height must be finite numbers");
            return ToolResult::err("x, y, width, height must be finite numbers");
        }

        let img = match capture_screenshot(serial) {
            Ok(i) => i,
            Err(e) => {
                log::error!("[ui_screenshot_region] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let crop_x = (x.max(0.0).min(u32::MAX as f64) as u32).min(img.width()); // SAFETY: coordinates are non-negative and bounded by u32::MAX
        let crop_y = (y.max(0.0).min(u32::MAX as f64) as u32).min(img.height()); // SAFETY: coordinates are non-negative and bounded by u32::MAX
        let crop_w = (width.min(u32::MAX as f64) as u32).min(img.width().saturating_sub(crop_x)); // SAFETY: width is non-negative and bounded by u32::MAX
        let crop_h = (height.min(u32::MAX as f64) as u32).min(img.height().saturating_sub(crop_y)); // SAFETY: height is non-negative and bounded by u32::MAX

        if crop_w == 0 || crop_h == 0 {
            log::error!("[ui_screenshot_region] Region is outside the screenshot bounds");
            return ToolResult::err("Region is outside the screenshot bounds");
        }

        let cropped = img.crop_imm(crop_x, crop_y, crop_w, crop_h);
        let mut buf = Vec::new();
        if let Err(e) =
            cropped.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        {
            log::error!("[ui_screenshot_region] Failed to encode cropped PNG: {e}");
            return ToolResult::err(format!("Failed to encode cropped PNG: {e}"));
        }
        let base64_data = base64::engine::general_purpose::STANDARD.encode(&buf);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(true));
        data.insert("base64".into(), json!(base64_data));
        data.insert("mimeType".into(), json!("image/png"));
        data.insert(
            "region".into(),
            json!({ "x": x, "y": y, "width": crop_w, "height": crop_h }),
        );
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        log::trace!("[ui_screenshot_region] completed successfully");
        ToolResult::ok(data)
    }
}
