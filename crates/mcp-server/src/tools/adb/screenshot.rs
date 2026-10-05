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

        // 1. Prefer the persistent UiAutomator2 server
        //    (`GET /session/:id/screenshot` — one local HTTP call). Otherwise
        //    stream `screencap -p` straight into memory (one ADB round trip),
        //    falling back to the remote-file + pull route when the stream is
        //    not a complete PNG (e.g. shell v1 devices that mangle binary
        //    output).
        let bytes = match crate::ui::uia2_server::servers().screenshot(serial) {
            Some(b) if is_complete_png(&b) => {
                log::debug!(
                    "[adb_screenshot] captured {} bytes via UiAutomator2 server",
                    b.len()
                );
                b
            }
            other => {
                if let Some(b) = &other {
                    log::debug!(
                        "[adb_screenshot] server screenshot invalid ({} bytes), using screencap",
                        b.len()
                    );
                }
                match screencap_or_file(&manager, serial) {
                    Ok(b) => b,
                    Err(error) => return failure(error, serial),
                }
            }
        };
        let base64_data = base64::engine::general_purpose::STANDARD.encode(&bytes);

        // 2. Optionally save to the user-specified output path.
        if let Some(out) = output_path.filter(|o| !o.is_empty()) {
            if let Err(e) = std::fs::write(out, &bytes) {
                log::error!("[adb_screenshot] Failed to write screenshot to {out}: {e}");
                return ToolResult::err(format!("Failed to write screenshot to {out}: {e}"));
            }
        }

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

const PNG_SIGNATURE: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
const PNG_IEND: &[u8] = &[0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82];

/// A PNG with its signature intact and a trailing `IEND` chunk.
fn is_complete_png(bytes: &[u8]) -> bool {
    bytes.len() > PNG_SIGNATURE.len() + PNG_IEND.len()
        && bytes.starts_with(PNG_SIGNATURE)
        && bytes.ends_with(PNG_IEND)
}

fn failure(error: Option<String>, serial: Option<&str>) -> ToolResult {
    let mut data = serde_json::Map::new();
    if let Some(s) = serial {
        data.insert("serial".into(), json!(s));
    }
    ToolResult {
        success: false,
        error,
        data,
        ..Default::default()
    }
}

/// `screencap -p` streamed into memory; falls back to the remote-file +
/// pull route when the stream is not a complete PNG.
fn screencap_or_file(
    manager: &AdbManager,
    serial: Option<&str>,
) -> Result<Vec<u8>, Option<String>> {
    match manager.shell_bytes(serial, "screencap -p") {
        Ok(b) if is_complete_png(&b) => {
            log::debug!("[adb_screenshot] captured {} bytes in memory", b.len());
            Ok(b)
        }
        other => {
            log::debug!(
                "[adb_screenshot] in-memory capture unusable ({}), using file fallback",
                other.map_or_else(|e| e, |b| format!("{} bytes, not a PNG", b.len()))
            );
            capture_via_file(manager, serial)
        }
    }
}

/// Legacy capture: `screencap` to a remote file, pull it to a local temp
/// file and read it back. Both temp files are always removed.
fn capture_via_file(manager: &AdbManager, serial: Option<&str>) -> Result<Vec<u8>, Option<String>> {
    let remote_path = format!("/sdcard/screenshot_{}.png", uuid::Uuid::new_v4());
    let cleanup_remote = || {
        let _ = manager.shell(serial, &format!("rm -f {remote_path}"));
    };
    let capture = manager.shell(serial, &format!("screencap -p {remote_path}"));
    if !capture.success {
        log::error!("[adb_screenshot] screencap failed: {:?}", capture.error);
        cleanup_remote();
        return Err(capture.error);
    }
    let local_tmp =
        std::env::temp_dir().join(format!("adb_screenshot_{}.png", uuid::Uuid::new_v4()));
    let pull = manager.pull(serial, &remote_path, &local_tmp.to_string_lossy());
    cleanup_remote();
    if !pull.success {
        log::error!("[adb_screenshot] pull failed: {:?}", pull.error);
        let _ = std::fs::remove_file(&local_tmp);
        return Err(pull.error);
    }
    let read = std::fs::read(&local_tmp);
    let _ = std::fs::remove_file(&local_tmp);
    read.map_err(|e| {
        log::error!("[adb_screenshot] Failed to read pulled screenshot: {e}");
        Some(format!("Failed to read pulled screenshot: {e}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_validation_requires_signature_and_iend() {
        let mut png = PNG_SIGNATURE.to_vec();
        png.extend_from_slice(&[0, 0, 0, 13]);
        png.extend_from_slice(b"IHDRdata");
        png.extend_from_slice(PNG_IEND);
        assert!(is_complete_png(&png));
        assert!(!is_complete_png(&png[..png.len() - 1]));
        let mut crlf = png.clone();
        crlf[4] = 0x0A;
        assert!(!is_complete_png(&crlf));
        assert!(!is_complete_png(b""));
    }
}
