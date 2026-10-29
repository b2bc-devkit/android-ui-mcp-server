//! `ui_ocr` tool — OCR on device screenshots using the external `tesseract` binary.
//!
//! Mirrors `src/tools/ui/OcrTool.ts` (which uses `tesseract.js` — a WASM build of
//! Tesseract). The Rust build shells out to the system `tesseract` executable,
//! which is widely available on all platforms (apt install tesseract-ocr,
//! brew install tesseract, Windows installer from UB Mannheim).
//!
//! Output format matches the TS version: `text`, `confidence`, `words` (with
//! bounding boxes when `returnWords` is set), and `lines`.

use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::Command;

pub(super) struct OcrTool;

impl OcrTool {
    pub(super) fn new() -> Self {
        Self
    }
}

/// Capture a full-device screenshot and return it as an `image::DynamicImage`.
///
/// Uses the ADB `framebuffer:` service (one round-trip, raw RGBA) and falls
/// back to `screencap -p` + pull when the device's framebuffer format isn't
/// supported.
fn capture_screenshot(serial: Option<&str>) -> Result<image::DynamicImage, String> {
    use crate::adb::AdbManager;
    let manager = AdbManager::new()?;

    match manager.framebuffer(serial) {
        Ok(img) => return Ok(framebuffer_to_image(img)),
        Err(e) => {
            log::debug!("[ui_ocr] framebuffer unavailable ({e}), falling back to screencap+pull");
        }
    }
    capture_screenshot_via_screencap(&manager, serial)
}

/// Wrap a raw framebuffer as a `DynamicImage`. RGBX_8888 framebuffers carry
/// an undefined X byte in the alpha slot, so alpha is forced opaque —
/// otherwise the PNG handed to tesseract could be (partly) transparent.
fn framebuffer_to_image(mut img: image::RgbaImage) -> image::DynamicImage {
    for px in img.pixels_mut() {
        px.0[3] = u8::MAX;
    }
    image::DynamicImage::ImageRgba8(img)
}

/// Legacy capture path: `screencap -p` to a device temp file, pull, decode.
fn capture_screenshot_via_screencap(
    manager: &crate::adb::AdbManager,
    serial: Option<&str>,
) -> Result<image::DynamicImage, String> {
    let remote_path = format!("/sdcard/screenshot_{}.png", uuid::Uuid::new_v4());
    let capture = manager.shell(serial, &format!("screencap -p {remote_path}"));
    if !capture.success {
        return Err(capture
            .error
            .unwrap_or_else(|| "screencap failed".to_string()));
    }

    let local_tmp = std::env::temp_dir().join(format!("ui_ocr_{}.png", uuid::Uuid::new_v4()));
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

/// Crop region spec (left, top, right, bottom) — matches the TS `OcrArgs.region`.
struct CropRegion {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

/// Parse the `region` argument (left/top/right/bottom) into a crop spec.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "f64 region coords -> u32 pixels; values clamped to >=0 and bounded by image dims"
)]
fn parse_region(region: &Value, img: &image::DynamicImage) -> Option<CropRegion> {
    let left = region.get("left").and_then(Value::as_f64).unwrap_or(0.0);
    let top = region.get("top").and_then(Value::as_f64).unwrap_or(0.0);
    let right = region.get("right").and_then(Value::as_f64)?;
    let bottom = region.get("bottom").and_then(Value::as_f64)?;
    if right <= left || bottom <= top {
        return None;
    }
    let (w, h) = (img.width(), img.height());
    let left = (left.max(0.0) as u32).min(w);
    let top = (top.max(0.0) as u32).min(h);
    let right = (right.max(0.0) as u32).min(w);
    let bottom = (bottom.max(0.0) as u32).min(h);
    if right <= left || bottom <= top {
        return None;
    }
    Some(CropRegion {
        left,
        top,
        width: right - left,
        height: bottom - top,
    })
}

/// TSV row from `tesseract ... tsv` output.
#[derive(Debug)]
struct TsvRow {
    level: i32,
    text: String,
    conf: f64,
    bbox: (i32, i32, i32, i32), // left, top, width, height
}

/// Parse Tesseract TSV output into rows.
fn parse_tsv(tsv: &str) -> Vec<TsvRow> {
    let mut rows = Vec::new();
    let mut lines = tsv.lines();
    // Skip header line.
    let _ = lines.next();
    for line in lines {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 12 {
            continue;
        }
        let level: i32 = fields[5].parse().unwrap_or(0);
        let text = fields[11].to_string();
        let conf: f64 = fields[10].parse().unwrap_or(-1.0);
        let left: i32 = fields[6].parse().unwrap_or(0);
        let top: i32 = fields[7].parse().unwrap_or(0);
        let width: i32 = fields[8].parse().unwrap_or(0);
        let height: i32 = fields[9].parse().unwrap_or(0);
        rows.push(TsvRow {
            level,
            text,
            conf,
            bbox: (left, top, width, height),
        });
    }
    rows
}

/// Run `tesseract <image> stdout tsv` and return the parsed TSV rows.
fn run_tesseract(image_path: &str, language: &str) -> Result<Vec<TsvRow>, String> {
    let mut cmd = Command::new("tesseract");
    cmd.arg(image_path)
        .arg("stdout")
        .arg("-l")
        .arg(language)
        .arg("tsv");
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let output = cmd.output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "tesseract binary not found. Install Tesseract OCR: \
                 Windows: https://github.com/UB-Mannheim/tesseract/wiki \
                 macOS: brew install tesseract \
                 Linux: apt install tesseract-ocr"
                .to_string()
        } else {
            format!("Failed to spawn tesseract: {e}")
        }
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("tesseract failed: {}", stderr.trim()));
    }
    let tsv = String::from_utf8_lossy(&output.stdout);
    Ok(parse_tsv(&tsv))
}

#[async_trait::async_trait]
impl McpTool for OcrTool {
    fn name(&self) -> &str {
        "ui_ocr"
    }

    fn description(&self) -> &str {
        "Perform OCR (Optical Character Recognition) on the device screen. \
         Extracts text from the screen or a specific region. \
         Returns text content along with word bounding boxes. \
         Useful for reading text from games, apps without accessibility info, \
         canvas/WebGL content, or verifying visual text content. \
         Requires the `tesseract` binary installed on the host."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": {
                    "type": "string",
                    "description": "Optional device serial to target when multiple Android devices are connected"
                },
                "region": {
                    "type": "object",
                    "description": "Screen region to OCR (optional — defaults to full screen)",
                    "properties": {
                        "left": { "type": "number" },
                        "top": { "type": "number" },
                        "right": { "type": "number" },
                        "bottom": { "type": "number" }
                    }
                },
                "language": {
                    "type": "string",
                    "description": "OCR language code (default: eng). Examples: eng, pol, deu, fra, spa",
                    "default": "eng"
                },
                "returnWords": {
                    "type": "boolean",
                    "description": "Include word-level bounding boxes in result (default: false)",
                    "default": false
                }
            },
            "required": []
        })
    }

    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "intentional f64->i32 truncation for coordinates"
    )]
    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_ocr] called with args: {args:?}");
        let serial = args.get("serial").and_then(Value::as_str);
        let language = args
            .get("language")
            .and_then(Value::as_str)
            .unwrap_or("eng");
        // Validate language code — tesseract accepts only alphanumeric + hyphens/underscores.
        if !language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            log::error!("[ui_ocr] Invalid language code: {language}");
            return ToolResult::err(format!("Invalid language code: {language}"));
        }
        let return_words = args
            .get("returnWords")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let region = args.get("region");

        // 1. Capture screenshot.
        let img = match capture_screenshot(serial) {
            Ok(i) => i,
            Err(e) => {
                log::error!("[ui_ocr] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // 2. Optionally crop to the requested region.
        let (processed_img, offset_x, offset_y) = if let Some(r) = region {
            if let Some(crop) = parse_region(r, &img) {
                let cropped = img.crop_imm(crop.left, crop.top, crop.width, crop.height);
                (cropped, crop.left as i32, crop.top as i32)
            } else {
                (img, 0, 0)
            }
        } else {
            (img, 0, 0)
        };

        // 3. Write the (optionally cropped) image to a temp file for tesseract.
        let img_path = std::env::temp_dir().join(format!("ui_ocr_{}.png", uuid::Uuid::new_v4()));
        let img_path_str = img_path.to_string_lossy().to_string();
        {
            let file = match std::fs::File::create(&img_path) {
                Ok(f) => f,
                Err(e) => {
                    log::error!("[ui_ocr] failed to create temp image: {e}");
                    return ToolResult::err(format!("Failed to create temp image: {e}"));
                }
            };
            let writer = std::io::BufWriter::new(file);
            if let Err(e) = processed_img.write_to(writer, image::ImageFormat::Png) {
                let _ = std::fs::remove_file(&img_path);
                log::error!("[ui_ocr] Failed to write temp PNG: {e}");
                return ToolResult::err(format!("Failed to write temp PNG: {e}"));
            }
        }

        // 4. Run tesseract.
        let tsv_rows = match run_tesseract(&img_path_str, language) {
            Ok(rows) => rows,
            Err(e) => {
                let _ = std::fs::remove_file(&img_path);
                log::error!("[ui_ocr] error: {e:?}");
                return ToolResult::err(e);
            }
        };
        let _ = std::fs::remove_file(&img_path);

        // 5. Build the response.
        // Level 5 = word, level 4 = line, level 3 = paragraph, etc.
        let words: Vec<&TsvRow> = tsv_rows
            .iter()
            .filter(|r| r.level == 5 && !r.text.is_empty() && r.conf >= 0.0)
            .collect();
        let lines: Vec<&TsvRow> = tsv_rows
            .iter()
            .filter(|r| r.level == 4 && !r.text.is_empty())
            .collect();

        // Full text: join line texts.
        let full_text: String = lines
            .iter()
            .map(|l| l.text.trim_end())
            .collect::<Vec<_>>()
            .join("\n");

        // Confidence: average of word confidences.
        let confidence = if words.is_empty() {
            0.0
        } else {
            words.iter().map(|w| w.conf).sum::<f64>() / words.len() as f64
        };

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(true));
        data.insert("text".into(), json!(full_text.trim()));
        data.insert("confidence".into(), json!(confidence.round() as i32));
        data.insert("language".into(), json!(language));
        data.insert("imageWidth".into(), json!(processed_img.width()));
        data.insert("imageHeight".into(), json!(processed_img.height()));

        if return_words {
            let words_json: Vec<Value> = words
                .iter()
                .map(|w| {
                    json!({
                        "text": w.text,
                        "confidence": w.conf.round() as i32,
                        "bbox": {
                            "x": w.bbox.0 + offset_x,
                            "y": w.bbox.1 + offset_y,
                            "width": w.bbox.2,
                            "height": w.bbox.3,
                        }
                    })
                })
                .collect();
            data.insert("words".into(), Value::Array(words_json));
            data.insert("wordCount".into(), json!(words.len()));
        }

        // Lines for easier processing.
        let lines_json: Vec<Value> = lines
            .iter()
            .map(|l| {
                json!({
                    "text": l.text.trim(),
                    "bbox": {
                        "x": l.bbox.0 + offset_x,
                        "y": l.bbox.1 + offset_y,
                        "width": l.bbox.2,
                        "height": l.bbox.3,
                    }
                })
            })
            .collect();
        data.insert("lines".into(), Value::Array(lines_json));

        if let Some(r) = region {
            data.insert("region".into(), json!(r));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        log::trace!("[ui_ocr] completed successfully");
        ToolResult::ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::framebuffer_to_image;

    #[test]
    fn framebuffer_to_image_forces_opaque_alpha() {
        let raw = image::RgbaImage::from_raw(2, 1, vec![10, 20, 30, 0, 40, 50, 60, 7]).unwrap();
        let img = framebuffer_to_image(raw).into_rgba8();
        assert_eq!(img.into_raw(), vec![10, 20, 30, 255, 40, 50, 60, 255]);
    }
}
