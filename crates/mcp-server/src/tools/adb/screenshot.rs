use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use base64::Engine as _;
use serde_json::{Value, json};

pub(super) struct ScreenshotTool;

impl ScreenshotTool {
    pub(super) fn new() -> Self {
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
                "quality": { "type": "number", "description": "Optional JPEG quality (1-100). If specified, the screenshot is encoded as JPEG and mimeType is image/jpeg" },
                "scale": { "type": "number", "description": "Optional scale factor to apply to the screenshot (e.g. 0.5 halves the resolution)" },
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
        let raw_bytes = match crate::ui::uia2_server::servers().screenshot(serial) {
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

        // Apply the optional transforms (crop → scale → encode). When none
        // are requested the original PNG bytes pass through untouched —
        // zero-cost fast path.
        let transforms_requested = region.is_some() || scale.is_some() || quality.is_some();
        let (bytes, mime_type) = if transforms_requested {
            match apply_transforms(&raw_bytes, region, scale, quality) {
                Ok(pair) => pair,
                Err(e) => {
                    log::error!("[adb_screenshot] transform error: {e}");
                    return failure(Some(e), serial);
                }
            }
        } else {
            (raw_bytes, "image/png".to_string())
        };
        let base64_data = base64::engine::general_purpose::STANDARD.encode(&bytes);

        // 2. Optionally save to the user-specified output path.
        if let Some(out) = output_path.filter(|o| !o.is_empty())
            && let Err(e) = std::fs::write(out, &bytes)
        {
            log::error!("[adb_screenshot] Failed to write screenshot to {out}: {e}");
            return ToolResult::err(format!("Failed to write screenshot to {out}: {e}"));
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
        data.insert("mimeType".into(), json!(mime_type));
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
            data.insert("qualityApplied".into(), json!(true));
        }
        if let Some(sc) = scale {
            data.insert("scale".into(), json!(sc));
            data.insert("scaleApplied".into(), json!(true));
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

/// Apply the optional crop/scale/encode transforms to raw PNG screenshot
/// bytes. Crop runs first (in device pixels), then scaling, then encoding —
/// JPEG when `quality` is given, PNG otherwise.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "f64 region/scale args -> u32 pixels; values are validated finite/positive and clamped to image bounds"
)]
fn apply_transforms(
    raw: &[u8],
    region: Option<&Value>,
    scale: Option<f64>,
    quality: Option<u64>,
) -> Result<(Vec<u8>, String), String> {
    let img =
        image::load_from_memory(raw).map_err(|e| format!("Failed to decode screenshot: {e}"))?;

    // 1. Crop to the requested region, clamped to the image bounds.
    let img = if let Some(r) = region {
        let x = r.get("x").and_then(Value::as_f64).unwrap_or(0.0);
        let y = r.get("y").and_then(Value::as_f64).unwrap_or(0.0);
        let width = r.get("width").and_then(Value::as_f64).unwrap_or(0.0);
        let height = r.get("height").and_then(Value::as_f64).unwrap_or(0.0);
        if ![x, y, width, height].iter().all(|v| v.is_finite()) {
            return Err("region coordinates must be finite numbers".to_string());
        }
        if width <= 0.0 || height <= 0.0 {
            return Err("region width and height must be positive".to_string());
        }
        let crop_x = (x.max(0.0).min(f64::from(u32::MAX)) as u32).min(img.width());
        let crop_y = (y.max(0.0).min(f64::from(u32::MAX)) as u32).min(img.height());
        let crop_w =
            (width.min(f64::from(u32::MAX)) as u32).min(img.width().saturating_sub(crop_x));
        let crop_h =
            (height.min(f64::from(u32::MAX)) as u32).min(img.height().saturating_sub(crop_y));
        if crop_w == 0 || crop_h == 0 {
            return Err("region is outside the screenshot bounds".to_string());
        }
        img.crop_imm(crop_x, crop_y, crop_w, crop_h)
    } else {
        img
    };

    // 2. Scale.
    let img = if let Some(sc) = scale {
        if !sc.is_finite() || sc <= 0.0 {
            return Err("scale must be a positive finite number".to_string());
        }
        let new_w = (f64::from(img.width()) * sc)
            .round()
            .max(1.0)
            .min(f64::from(u32::MAX)) as u32;
        let new_h = (f64::from(img.height()) * sc)
            .round()
            .max(1.0)
            .min(f64::from(u32::MAX)) as u32;
        img.resize(new_w, new_h, image::imageops::FilterType::Triangle)
    } else {
        img
    };

    // 3. Encode — JPEG when a quality is given, PNG otherwise.
    let mut buf = Vec::new();
    if let Some(q) = quality {
        if !(1..=100).contains(&q) {
            return Err("quality must be between 1 and 100".to_string());
        }
        let quality_u8 =
            u8::try_from(q).map_err(|_| "quality must be between 1 and 100".to_string())?;
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality_u8);
        img.write_with_encoder(encoder)
            .map_err(|e| format!("Failed to encode JPEG screenshot: {e}"))?;
        Ok((buf, "image/jpeg".to_string()))
    } else {
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .map_err(|e| format!("Failed to encode PNG screenshot: {e}"))?;
        Ok((buf, "image/png".to_string()))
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
    capture_via_file_at(manager, serial, &remote_path)
}

/// `capture_via_file` with an explicit remote path — split out so tests can
/// seed the fake ADB filesystem (the production path embeds a random UUID
/// that cannot be pre-seeded).
fn capture_via_file_at(
    manager: &AdbManager,
    serial: Option<&str>,
    remote_path: &str,
) -> Result<Vec<u8>, Option<String>> {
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
    let local_tmp_str = local_tmp.to_string_lossy().into_owned();
    let pull = manager.pull(serial, remote_path, &local_tmp_str);
    cleanup_remote();
    if !pull.success {
        log::error!("[adb_screenshot] pull failed: {:?}", pull.error);
        let _ = std::fs::remove_file(&local_tmp);
        return Err(pull.error);
    }
    read_pulled_png(&local_tmp)
}

/// Read back the pulled screenshot bytes, removing the temp file. Split out
/// so tests can exercise the read-failure mapping with a path that
/// `std::fs::read` cannot open (a successful `pull` always leaves a readable
/// file, so the failure is unreachable through `capture_via_file_at`).
fn read_pulled_png(local_tmp: &std::path::Path) -> Result<Vec<u8>, Option<String>> {
    let read = std::fs::read(local_tmp);
    let _ = std::fs::remove_file(local_tmp);
    read.map_err(|e| {
        log::error!("[adb_screenshot] Failed to read pulled screenshot: {e}");
        Some(format!("Failed to read pulled screenshot: {e}"))
    })
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb/EnvGuard/fake_adb_lock are RAII guards that must stay alive for the whole test"
    )]
    use super::*;
    use crate::testutil::{FakeAdb, FakeDevice, ShellReply};
    use serde_json::json;

    /// Minimal PNG: signature + IHDR-ish chunk + IEND (passes is_complete_png).
    fn fake_png() -> Vec<u8> {
        let mut png = PNG_SIGNATURE.to_vec();
        png.extend_from_slice(&[0, 0, 0, 13]);
        png.extend_from_slice(b"IHDRdata");
        png.extend_from_slice(PNG_IEND);
        png
    }

    /// Real decodable PNG of a solid-colour image — required for the
    /// transform tests, which actually decode the capture.
    fn real_png(width: u32, height: u32) -> Vec<u8> {
        let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            width,
            height,
            image::Rgba([120, 130, 140, 255]),
        ));
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("encode real png");
        png
    }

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

    /// Serial unique to these tests — guarantees no UiAutomator2 session
    /// registered by other tests can satisfy `servers().screenshot(serial)`.
    const SERIAL: &str = "shot-emu";

    #[tokio::test]
    async fn execute_streams_complete_png() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(SERIAL)]);
        fake.on_shell(None, "screencap -p", ShellReply::bytes(fake_png()));
        fake.shell_text("wm density", "440\n");
        fake.shell_text("getprop ro.sf.lcd_density", "440\n");
        let tool = ScreenshotTool::new();
        let result = tool.execute(&json!({"serial": SERIAL})).await;
        assert!(result.success, "{:?}", result.error);
        let data = &result.data;
        assert_eq!(data["mimeType"], json!("image/png"));
        assert_eq!(data["serial"], json!(SERIAL));
        assert_eq!(data["wmDensity"], json!("440"));
        assert_eq!(data["lcdDensity"], json!("440"));
        // No outputPath → path is null.
        assert!(data["path"].is_null());
        // Without transforms the original capture bytes pass through untouched.
        let b64 = data["base64"].as_str().unwrap();
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();
        assert_eq!(decoded, fake_png());
    }

    #[tokio::test]
    async fn execute_applies_region_scale_and_quality_transforms() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(SERIAL)]);
        fake.on_shell(None, "screencap -p", ShellReply::bytes(real_png(100, 80)));
        fake.shell_text("wm density", "440\n");
        fake.shell_text("getprop ro.sf.lcd_density", "440\n");
        let tool = ScreenshotTool::new();
        let result = tool
            .execute(&json!({
                "serial": SERIAL,
                "quality": 80,
                "scale": 0.5,
                "region": {"x": 10, "y": 20, "width": 40, "height": 40},
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        let data = &result.data;
        assert_eq!(data["mimeType"], json!("image/jpeg"));
        assert_eq!(data["quality"], json!(80));
        assert_eq!(data["qualityApplied"], json!(true));
        assert_eq!(data["scale"], json!(0.5));
        assert_eq!(data["scaleApplied"], json!(true));
        assert_eq!(data["region"]["width"], json!(40));
        // Crop 40x40 then scale 0.5 → 20x20 JPEG.
        let b64 = data["base64"].as_str().unwrap();
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();
        let img = image::load_from_memory(&decoded).expect("decode transformed");
        assert_eq!(img.width(), 20);
        assert_eq!(img.height(), 20);
    }

    #[test]
    fn apply_transforms_validates_inputs() {
        let png = real_png(20, 20);
        // Non-positive width.
        let err = apply_transforms(
            &png,
            Some(&json!({"x": 0, "y": 0, "width": 0, "height": 5})),
            None,
            None,
        )
        .unwrap_err();
        assert!(err.contains("positive"), "{err}");
        // Region fully outside the image.
        let err = apply_transforms(
            &png,
            Some(&json!({"x": 500, "y": 0, "width": 5, "height": 5})),
            None,
            None,
        )
        .unwrap_err();
        assert!(err.contains("outside"), "{err}");
        // Invalid scale.
        let err = apply_transforms(&png, None, Some(0.0), None).unwrap_err();
        assert!(err.contains("scale"), "{err}");
        // Invalid quality.
        let err = apply_transforms(&png, None, None, Some(0)).unwrap_err();
        assert!(err.contains("quality"), "{err}");
        let err = apply_transforms(&png, None, None, Some(101)).unwrap_err();
        assert!(err.contains("quality"), "{err}");
        // Garbage input bytes.
        let err = apply_transforms(b"not-a-png", None, Some(1.0), None).unwrap_err();
        assert!(err.contains("decode"), "{err}");
        // Region clamped to the image bounds succeeds partially outside.
        let (bytes, mime) = apply_transforms(
            &png,
            Some(&json!({"x": 10, "y": 10, "width": 100, "height": 100})),
            None,
            None,
        )
        .unwrap();
        assert_eq!(mime, "image/png");
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!(img.width(), 10);
        assert_eq!(img.height(), 10);
    }

    #[tokio::test]
    async fn execute_writes_output_path_and_handles_density_edges() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(SERIAL)]);
        fake.on_shell(None, "screencap -p", ShellReply::bytes(fake_png()));
        // Empty wm density → `wmDensity` is present but empty; the lcd
        // density query has an explicit non-empty check → key stays absent.
        fake.shell_text("wm density", "");
        fake.shell_text("getprop ro.sf.lcd_density", "   \n");
        let tool = ScreenshotTool::new();
        let out = std::env::temp_dir().join(format!("adb_shot_test_{}.png", uuid::Uuid::new_v4()));
        let result = tool
            .execute(&json!({"serial": SERIAL, "outputPath": out.to_str().unwrap()}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["path"], json!(out.to_str().unwrap()));
        assert_eq!(result.data["wmDensity"], json!(""));
        assert!(!result.data.contains_key("lcdDensity"));
        assert_eq!(std::fs::read(&out).unwrap(), fake_png());
        let _ = std::fs::remove_file(&out);
    }

    #[tokio::test]
    async fn execute_fails_when_output_path_unwritable() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(SERIAL)]);
        fake.on_shell(None, "screencap -p", ShellReply::bytes(fake_png()));
        let tool = ScreenshotTool::new();
        let bad = std::env::temp_dir()
            .join("adb_shot_no_such_dir_xyz")
            .join("shot.png");
        let result = tool
            .execute(&json!({"serial": SERIAL, "outputPath": bad.to_str().unwrap()}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Failed to write screenshot"));
    }

    #[tokio::test]
    async fn execute_falls_back_to_file_when_stream_is_not_png() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(SERIAL)]);
        // In-memory capture returns garbage → file fallback → remote file is
        // missing on the device → pull fails → tool reports failure.
        // Register the more specific `/sdcard` needle first (first match wins).
        fake.shell_text("screencap -p /sdcard", "ok");
        fake.shell_text("screencap -p", "not-a-png");
        let tool = ScreenshotTool::new();
        let result = tool.execute(&json!({"serial": SERIAL})).await;
        assert!(!result.success);
        assert_eq!(result.data["serial"], json!(SERIAL));
    }

    #[tokio::test]
    async fn execute_fails_when_screencap_fails() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(SERIAL)]);
        fake.on_shell(
            Some(SERIAL),
            "screencap -p",
            ShellReply::fail("screencap exploded"),
        );
        let tool = ScreenshotTool::new();
        let result = tool.execute(&json!({"serial": SERIAL})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("screencap exploded"));
    }

    #[tokio::test]
    async fn capture_via_file_at_success_and_failures() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(SERIAL)]);
        let mgr = AdbManager::new().unwrap();

        // Pull succeeds when the remote file is seeded.
        let remote = "/sdcard/known_shot.png";
        fake.seed_file(remote, b"png-bytes");
        fake.shell_text(&format!("screencap -p {remote}"), "ok");
        let bytes = capture_via_file_at(&mgr, Some(SERIAL), remote).unwrap();
        assert_eq!(bytes, b"png-bytes");

        // screencap to the remote file fails → error propagates, cleanup runs.
        fake.on_shell(
            Some(SERIAL),
            "screencap -p /sdcard/fail.png",
            ShellReply::fail("cap fail"),
        );
        let err = capture_via_file_at(&mgr, Some(SERIAL), "/sdcard/fail.png").unwrap_err();
        assert!(err.unwrap().contains("cap fail"));

        // Remote file missing → pull fails → error propagates.
        let err = capture_via_file_at(&mgr, Some(SERIAL), "/sdcard/missing.png").unwrap_err();
        assert!(err.is_some());
    }

    #[test]
    fn failure_without_serial_omits_serial_key() {
        let result = failure(Some("boom".to_string()), None);
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("boom"));
        assert!(!result.data.contains_key("serial"));
    }

    #[test]
    fn read_pulled_png_reports_read_failure() {
        // A path `std::fs::read` cannot open — the pull-failure arm of
        // `capture_via_file_at` returns earlier, so this mapping is only
        // reachable through the helper directly.
        let missing = std::env::temp_dir().join(format!(
            "adb_screenshot_missing_{}.png",
            uuid::Uuid::new_v4()
        ));
        let err = read_pulled_png(&missing).unwrap_err();
        let msg = err.expect("read failure must produce an error message");
        assert!(msg.contains("Failed to read pulled screenshot"), "{msg}");
    }
}
