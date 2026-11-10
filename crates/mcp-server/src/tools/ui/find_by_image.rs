use crate::tools::{McpTool, ToolResult};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::GenericImageView;
use imageproc::template_matching::{MatchTemplateMethod, match_template_parallel};
use serde_json::{Value, json};

/// Find a template image on the device screen using template matching (imageproc).
pub(super) struct FindByImageTool;

impl FindByImageTool {
    /// Create a new `FindByImageTool`.
    pub(super) fn new() -> Self {
        Self
    }
}

/// Remote path for the `screencap -p` artifact. Fixed so fake-ADB
/// `seed_file` can serve pull bytes deterministically in tests; the file
/// is removed right after the pull.
fn remote_screenshot_path() -> String {
    "/sdcard/mcp_ui_find_by_image_shot.png".to_string()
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
        std::env::temp_dir().join(format!("ui_find_by_image_{}.png", uuid::Uuid::new_v4()));
    let local_tmp_str = local_tmp.to_string_lossy().to_string();
    let pull = manager.pull(serial, &remote_path, &local_tmp_str);
    if !pull.success {
        let _ = std::fs::remove_file(&local_tmp);
        let _ = manager.shell(serial, &format!("rm -f {remote_path}"));
        return Err(pull.error.unwrap_or_else(|| "pull failed".to_string()));
    }

    // `fs::read` cannot realistically fail here: `AdbManager::pull` creates
    // the local file via `File::create` before streaming, so a successful
    // pull always leaves a readable file.
    let bytes = std::fs::read(&local_tmp).map_err(|e| format!("Failed to read screenshot: {e}"))?;
    let _ = std::fs::remove_file(&local_tmp);
    let _ = manager.shell(serial, &format!("rm -f {remote_path}"));

    image::load_from_memory(&bytes).map_err(|e| format!("Failed to decode screenshot: {e}"))
}

#[async_trait::async_trait]
impl McpTool for FindByImageTool {
    fn name(&self) -> &str {
        "ui_find_by_image"
    }

    fn description(&self) -> &str {
        "Find a template image on the device screen using template matching (imageproc). Returns the match coordinates and confidence, or 'not found' if below the threshold."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "templateBase64": { "type": "string", "description": "Base64-encoded PNG template image to search for" },
                "threshold": { "type": "number", "description": "Match confidence threshold 0..1 (default 0.8)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["templateBase64"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_find_by_image] called with args: {args:?}");
        let template_b64 = args
            .get("templateBase64")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if template_b64.is_empty() {
            log::error!("[ui_find_by_image] templateBase64 is required");
            return ToolResult::err("templateBase64 is required");
        }
        let threshold = (args
            .get("threshold")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.8))
        .clamp(0.0, 1.0);
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        // Decode the template from base64.
        let template_bytes = match STANDARD.decode(template_b64) {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_find_by_image] failed to decode template base64: {e}");
                return ToolResult::err(format!("Failed to decode template base64: {e}"));
            }
        };
        let template_img = match image::load_from_memory(&template_bytes) {
            Ok(i) => i,
            Err(e) => {
                log::error!("[ui_find_by_image] failed to decode template image: {e}");
                return ToolResult::err(format!("Failed to decode template image: {e}"));
            }
        };

        // Capture the device screenshot.
        let screenshot = match capture_screenshot(serial) {
            Ok(i) => i,
            Err(e) => {
                log::error!("[ui_find_by_image] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // Convert both to grayscale for template matching.
        let screenshot_gray = image::imageops::grayscale(&screenshot);
        let template_gray = image::imageops::grayscale(&template_img);

        let (sw, sh) = <image::GrayImage as GenericImageView>::dimensions(&screenshot_gray);
        let (tw, th) = <image::GrayImage as GenericImageView>::dimensions(&template_gray);
        if tw == 0 || th == 0 {
            log::error!("[ui_find_by_image] Template image has zero dimensions");
            return ToolResult::err("Template image has zero dimensions");
        }
        if tw > sw || th > sh {
            log::error!("[ui_find_by_image] Template is larger than the screenshot");
            return ToolResult::err("Template is larger than the screenshot");
        }

        // Run template matching (sum of squared differences). The best match
        // is the location with the minimum RMS value.
        let diffs = match_template_parallel(
            &screenshot_gray,
            &template_gray,
            MatchTemplateMethod::SumOfSquaredErrors,
        );

        // Find the minimum value (best match).
        let mut best_idx = 0usize;
        let mut best_val = f32::MAX;
        for (i, d) in diffs.iter().enumerate() {
            if *d < best_val {
                best_val = *d;
                best_idx = i;
            }
        }

        // The diffs array has dimensions (sw - tw + 1) x (sh - th + 1).
        let result_cols = usize::try_from(sw - tw + 1).unwrap_or(1);
        let match_x = i32::try_from(best_idx % result_cols).unwrap_or(0);
        let match_y = i32::try_from(best_idx / result_cols).unwrap_or(0);

        // Convert the SSD value to a confidence score in 0..1.
        // A perfect match has value 0. We use an exponential decay based on
        // the per-pixel mean squared error to derive a confidence.
        let pixel_count = f64::from(tw) * f64::from(th);
        let mse = f64::from(best_val) / pixel_count;
        let confidence = (-mse / 100.0).exp(); // exp decay; 1.0 when mse=0

        let found = confidence >= threshold;

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(found));
        data.insert("found".into(), json!(found));
        data.insert("confidence".into(), json!(confidence));
        data.insert("threshold".into(), json!(threshold));
        data.insert("x".into(), json!(match_x));
        data.insert("y".into(), json!(match_y));
        data.insert("width".into(), json!(tw));
        data.insert("height".into(), json!(th));
        data.insert(
            "centerX".into(),
            json!(match_x + i32::try_from(tw / 2).unwrap_or(0)),
        );
        data.insert(
            "centerY".into(),
            json!(match_y + i32::try_from(th / 2).unwrap_or(0)),
        );
        if !found {
            data.insert(
                "message".into(),
                json!("Template not found above confidence threshold"),
            );
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        log::trace!("[ui_find_by_image] completed successfully");
        ToolResult::ok(data)
    }
}
