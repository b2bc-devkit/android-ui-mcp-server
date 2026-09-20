use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use base64::Engine as _;
use serde_json::{Value, json};

pub struct ScreenshotTool;

impl ScreenshotTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ScreenshotTool {
    fn name(&self) -> &str {
        "adb_screenshot"
    }

    fn description(&self) -> &str {
        "Capture a screenshot from the connected Android device and return it as base64-encoded PNG data."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "outputPath": { "type": "string", "description": "Optional local path to save the screenshot file" },
                "region": {
                    "type": "object",
                    "description": "Optional crop region { x, y, width, height } in device pixels",
                    "properties": {
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "width": { "type": "number" },
                        "height": { "type": "number" }
                    }
                },
                "quality": { "type": "number", "description": "Optional JPEG quality (1-100). If specified, the mimeType is intended to be image/jpeg (PNG is still returned for now)" },
                "scale": { "type": "number", "description": "Optional scale factor to apply to the screenshot" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_screenshot] called with args: {args:?}");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);
        let output_path = args.get("outputPath").and_then(serde_json::Value::as_str);
        let quality = args.get("quality").and_then(serde_json::Value::as_u64);
        let scale = args.get("scale").and_then(serde_json::Value::as_f64);
        let region = args.get("region");
        log::debug!(
            "[adb_screenshot] serial={serial:?} output_path={output_path:?} quality={quality:?} scale={scale:?} region={region:?}"
        );

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_screenshot] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // 1. Capture the screenshot on the device.
        let remote_path = format!("/sdcard/screenshot_{}.png", uuid::Uuid::new_v4());
        log::debug!("[adb_screenshot] capturing screenshot to remote path: {remote_path}");
        let capture = manager.shell(serial, &format!("screencap -p {remote_path}"));
        if !capture.success {
            log::error!("[adb_screenshot] screencap failed: {:?}", capture.error);
            // Clean up the remote file best-effort even on capture failure.
            let _ = manager.shell(serial, &format!("rm -f {remote_path}"));
            return ToolResult {
                success: false,
                error: capture.error,
                data: {
                    let mut d = serde_json::Map::new();
                    if let Some(s) = serial {
                        d.insert("serial".into(), json!(s));
                    }
                    d
                },
            };
        }

        // 2. Pull the screenshot to a local temp file.
        let local_tmp =
            std::env::temp_dir().join(format!("adb_screenshot_{}.png", uuid::Uuid::new_v4()));
        let local_tmp_str = local_tmp.to_string_lossy().to_string();
        log::debug!("[adb_screenshot] pulling screenshot to local temp: {local_tmp_str}");
        let pull = manager.pull(serial, &remote_path, &local_tmp_str);
        if !pull.success {
            log::error!("[adb_screenshot] pull failed: {:?}", pull.error);
            // Clean up the remote file best-effort.
            let _ = manager.shell(serial, &format!("rm -f {remote_path}"));
            return ToolResult {
                success: false,
                error: pull.error,
                data: {
                    let mut d = serde_json::Map::new();
                    if let Some(s) = serial {
                        d.insert("serial".into(), json!(s));
                    }
                    d
                },
            };
        }

        // 3. Read the file and encode as base64.
        let bytes = match std::fs::read(&local_tmp) {
            Ok(b) => {
                log::debug!("[adb_screenshot] read {} bytes from temp file", b.len());
                b
            }
            Err(e) => {
                let _ = std::fs::remove_file(&local_tmp);
                let _ = manager.shell(serial, &format!("rm -f {remote_path}"));
                log::error!("[adb_screenshot] Failed to read pulled screenshot: {e}");
                return ToolResult::err(format!("Failed to read pulled screenshot: {e}"));
            }
        };
        let base64_data = base64::engine::general_purpose::STANDARD.encode(&bytes);

        // 4. Optionally copy to the user-specified output path.
        if let Some(out) = output_path {
            if !out.is_empty() {
                if let Err(e) = std::fs::copy(&local_tmp, out) {
                    let _ = std::fs::remove_file(&local_tmp);
                    let _ = manager.shell(serial, &format!("rm -f {remote_path}"));
                    log::error!("[adb_screenshot] Failed to copy screenshot to {out}: {e}");
                    return ToolResult::err(format!("Failed to copy screenshot to {out}: {e}"));
                }
            }
        }

        // 5. Clean up local temp + remote file.
        let _ = std::fs::remove_file(&local_tmp);
        let _ = manager.shell(serial, &format!("rm -f {remote_path}"));

        // 6. Query device density for coordinate-system context.
        let mut density: Option<String> = None;
        let wm_density = manager.shell(serial, "wm density");
        if let Some(out) = &wm_density.output {
            density = Some(out.trim().to_string());
        }
        let mut lcd_density: Option<String> = None;
        let prop_density = manager.shell(serial, "getprop ro.sf.lcd_density");
        if let Some(out) = &prop_density.output {
            let trimmed = out.trim();
            if !trimmed.is_empty() {
                lcd_density = Some(trimmed.to_string());
            }
        }

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(true));
        data.insert("base64".into(), json!(base64_data));
        data.insert("mimeType".into(), json!("image/png"));
        if let Some(out) = output_path {
            data.insert("path".into(), json!(out));
        } else {
            // No output path specified — the temp file was already deleted.
            // Return null so clients don't try to read a non-existent file.
            data.insert("path".into(), json!(null));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        data.insert("coordinateSystem".into(), json!("device-pixels"));
        if let Some(q) = quality {
            data.insert("quality".into(), json!(q));
            data.insert("qualityApplied".into(), json!(false));
        }
        if let Some(sc) = scale {
            data.insert("scale".into(), json!(sc));
            data.insert("scaleApplied".into(), json!(false));
        }
        if let Some(r) = region {
            data.insert("region".into(), json!(r));
        }
        if let Some(d) = density {
            data.insert("wmDensity".into(), json!(d));
        }
        if let Some(d) = lcd_density {
            data.insert("lcdDensity".into(), json!(d));
        }

        log::trace!("[adb_screenshot] completed successfully");
        ToolResult::ok(data)
    }
}
