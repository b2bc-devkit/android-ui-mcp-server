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

/// Remote path for the `screencap -p` artifact. Fixed so fake-ADB
/// `seed_file` can serve pull bytes deterministically in tests; the file
/// is removed right after the pull.
fn remote_screenshot_path() -> String {
    "/sdcard/mcp_ui_ocr_shot.png".to_string()
}

/// Legacy capture path: `screencap -p` to a device temp file, pull, decode.
fn capture_screenshot_via_screencap(
    manager: &crate::adb::AdbManager,
    serial: Option<&str>,
) -> Result<image::DynamicImage, String> {
    let remote_path = remote_screenshot_path();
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
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb is an RAII guard that must stay alive for the whole test"
    )]
    use super::{
        CropRegion, OcrTool, framebuffer_to_image, parse_region, parse_tsv, remote_screenshot_path,
        run_tesseract,
    };
    use crate::adb::{AdbResult, adb_pull_result_next, adb_shell_result_next};
    use crate::testutil::{EnvGuard, FakeAdb, FakeDevice, ShellReply};
    use crate::tools::McpTool;
    use serde_json::json;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    #[test]
    fn framebuffer_to_image_forces_opaque_alpha() {
        let raw = image::RgbaImage::from_raw(2, 1, vec![10, 20, 30, 0, 40, 50, 60, 7]).unwrap();
        let img = framebuffer_to_image(raw).into_rgba8();
        assert_eq!(img.into_raw(), vec![10, 20, 30, 255, 40, 50, 60, 255]);
    }

    #[test]
    fn parse_region_validates_and_clamps() {
        let img = image::DynamicImage::ImageRgba8(image::RgbaImage::new(100, 50));
        // Missing right/bottom → None.
        assert!(parse_region(&json!({"left": 0, "top": 0}), &img).is_none());
        // Inverted ranges → None (raw and post-clamp).
        assert!(
            parse_region(
                &json!({"left": 10, "top": 0, "right": 5, "bottom": 20}),
                &img
            )
            .is_none()
        );
        assert!(
            parse_region(
                &json!({"left": 0, "top": 20, "right": 50, "bottom": 10}),
                &img
            )
            .is_none()
        );
        assert!(
            parse_region(
                &json!({"left": 200, "top": 0, "right": 300, "bottom": 50}),
                &img
            )
            .is_none()
        );
        // Out-of-bounds coords clamp to the image.
        let c: CropRegion = parse_region(
            &json!({"left": -5, "top": -5, "right": 500, "bottom": 500}),
            &img,
        )
        .unwrap();
        assert_eq!((c.left, c.top, c.width, c.height), (0, 0, 100, 50));
        // left/top default to 0.
        let c = parse_region(&json!({"right": 50, "bottom": 25}), &img).unwrap();
        assert_eq!((c.left, c.top, c.width, c.height), (0, 0, 50, 25));
    }

    #[test]
    fn parse_tsv_skips_header_and_short_rows() {
        let tsv = "level\tpage\tblock\tpar\tline\tword\tleft\ttop\twidth\theight\tconf\ttext\n\
                   1\t1\t0\t0\t0\t0\t0\t0\t10\t10\t-1\t\n\
                   short\n\
                   x\t1\t1\t1\t1\t9\tbad\t2\t3\t4\tabc\tHi\n";
        let rows = parse_tsv(tsv);
        // Header + "short" skipped; two 12-field rows kept with parse fallbacks.
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].level, 0); // fields[5] = "0"
        assert_eq!(rows[0].text, "");
        assert_eq!(rows[0].conf, -1.0);
        assert_eq!(rows[1].level, 9);
        assert_eq!(rows[1].text, "Hi");
        assert_eq!(rows[1].conf, -1.0); // "abc" unparseable → -1
        assert_eq!(rows[1].bbox, (0, 2, 3, 4)); // "bad" → 0
    }

    // ------------------------------------------------------------------
    // Fake `tesseract` binary — compiled once per test process with rustc.
    // Honors MCP_TEST_TESSERACT_TSV (printed verbatim) and
    // MCP_TEST_TESSERACT_EXIT (forced exit code + stderr).
    // ------------------------------------------------------------------

    /// TSV shaped for this module's `parse_tsv`: col index 5 acts as the
    /// level (4 = line, 5 = word), col 10 = conf, col 11 = text.
    const FAKE_TSV: &str = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
1\t1\t0\t0\t0\t0\t0\t0\t100\t50\t-1\t\n\
4\t1\t1\t1\t1\t4\t10\t10\t80\t20\t-1\tHello World\n\
5\t1\t1\t1\t1\t5\t10\t10\t30\t20\t96.5\tHello\n\
5\t1\t1\t1\t1\t5\t45\t10\t45\t20\t88.0\tWorld\n";

    /// Platform-specific executable name for the fake `tesseract` — a
    /// `cfg`-selected constant so no dead `else` branch is ever compiled.
    #[cfg(windows)]
    const TESSERACT_EXE: &str = "tesseract.exe";
    #[cfg(not(windows))]
    const TESSERACT_EXE: &str = "tesseract";

    fn fake_tesseract_dir() -> PathBuf {
        static DIR: OnceLock<PathBuf> = OnceLock::new();
        DIR.get_or_init(|| {
            let dir =
                std::env::temp_dir().join(format!("mcp-fake-tesseract-{}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("fake tesseract dir");
            let src = dir.join("tess.rs");
            std::fs::write(
                &src,
                "fn main() {\n\
                 \x20   if let Ok(c) = std::env::var(\"MCP_TEST_TESSERACT_EXIT\") {\n\
                 \x20       eprintln!(\"mock tesseract forced failure\");\n\
                 \x20       std::process::exit(c.parse::<i32>().unwrap_or(1));\n\
                 \x20   }\n\
                 \x20   if let Ok(t) = std::env::var(\"MCP_TEST_TESSERACT_TSV\") {\n\
                 \x20       print!(\"{}\", t);\n\
                 \x20   }\n\
                 }\n",
            )
            .expect("fake tesseract source");
            let out = dir.join(TESSERACT_EXE);
            let status = std::process::Command::new("rustc")
                .arg("--edition")
                .arg("2021")
                .arg(&src)
                .arg("-o")
                .arg(&out)
                .status()
                .expect("rustc must be available to build the fake tesseract");
            assert!(status.success(), "fake tesseract compile failed");
            dir
        })
        .clone()
    }

    /// Prepend the fake-tesseract dir to PATH (restored by `EnvGuard`).
    fn install_fake_tesseract(env: &mut EnvGuard) {
        let mut paths = vec![fake_tesseract_dir()];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        let joined = std::env::join_paths(paths).expect("join PATH");
        env.set("PATH", joined.to_string_lossy().as_ref());
    }

    #[tokio::test]
    async fn ocr_execute_end_to_end_with_fake_tesseract() {
        // EnvGuard before FakeAdb — canonical test-lock order is ENV -> FAKE.
        let mut env = EnvGuard::new();
        install_fake_tesseract(&mut env);
        env.set("MCP_TEST_TESSERACT_TSV", FAKE_TSV);
        env.remove("MCP_TEST_TESSERACT_EXIT");

        let adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-ocr")]);
        // 100x50 framebuffer → capture without any shell/screencap.
        let mut rgba = vec![0u8; 100 * 50 * 4];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[200, 200, 200, 255]);
        }
        adb.set_framebuffer(100, 50, rgba);

        let r = OcrTool::new()
            .execute(&json!({
                "serial": "dev-ocr",
                "language": "eng",
                "returnWords": true,
                "region": {"left": 10, "top": 5, "right": 60, "bottom": 45},
            }))
            .await;
        assert!(r.success, "err={:?} data={:?}", r.error, r.data);
        assert_eq!(r.data["text"], json!("Hello World"));
        assert_eq!(r.data["confidence"], json!(92));
        assert_eq!(r.data["language"], json!("eng"));
        // Cropped to 50x40; word bboxes shifted by the crop origin (10,5).
        assert_eq!(r.data["imageWidth"], json!(50));
        assert_eq!(r.data["imageHeight"], json!(40));
        assert_eq!(r.data["wordCount"], json!(2));
        let words = r.data["words"].as_array().unwrap();
        assert_eq!(words[0]["text"], json!("Hello"));
        assert_eq!(words[0]["bbox"]["x"], json!(20));
        assert_eq!(words[0]["bbox"]["y"], json!(15));
        assert_eq!(words[0]["bbox"]["width"], json!(30));
        assert_eq!(r.data["lines"].as_array().unwrap().len(), 1);
        assert!(r.data.get("region").is_some());
        assert_eq!(r.data["serial"], json!("dev-ocr"));
    }

    #[tokio::test]
    async fn ocr_screencap_fallback_and_tesseract_failure() {
        // EnvGuard before FakeAdb — canonical test-lock order is ENV -> FAKE.
        let mut env = EnvGuard::new();
        install_fake_tesseract(&mut env);
        env.set("MCP_TEST_TESSERACT_EXIT", "3");

        let adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-ocr2")]);
        // No framebuffer → screencap+pull path; seed the deterministic
        // remote path with a real PNG.
        let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            20,
            20,
            image::Rgba([9, 9, 9, 255]),
        ));
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        adb.seed_file(remote_screenshot_path().as_str(), png);

        let r = OcrTool::new().execute(&json!({"serial": "dev-ocr2"})).await;
        assert!(!r.success);
        let err = r.error.unwrap();
        assert!(err.contains("tesseract failed"), "err: {err}");
        assert!(adb.saw_request("screencap"));
        assert!(adb.saw_request("rm -f"));
    }

    #[tokio::test]
    async fn ocr_capture_failures_surface_errors() {
        // No device at all → shell/framebuffer calls fail.
        {
            let _adb = FakeAdb::start_with(vec![]);
            let r = OcrTool::new().execute(&json!({"serial": "ghost"})).await;
            assert!(!r.success);
        }

        // Device present but screencap fails and no framebuffer.
        let adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-ocr3")]);
        adb.on_shell(
            Some("dev-ocr3"),
            "screencap",
            ShellReply::fail("no display"),
        );
        let r = OcrTool::new().execute(&json!({"serial": "dev-ocr3"})).await;
        assert!(!r.success);
        assert!(r.error.is_some());
    }

    #[tokio::test]
    async fn ocr_pull_failure_surfaces_error() {
        let _adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-ocr4")]);
        // No framebuffer → screencap path; screencap "succeeds" but the remote
        // file was never seeded → pull fails and the cleanup arm runs.
        let r = OcrTool::new().execute(&json!({"serial": "dev-ocr4"})).await;
        assert!(!r.success);
        assert!(r.error.unwrap().contains("pull"));
    }

    /// `error: None` `AdbResult`s are unreachable through the real protocol —
    /// `capture_screenshot_via_screencap` must still surface a fallback message
    /// via `unwrap_or_else`. The shell/pull overrides inject such results.
    #[tokio::test]
    async fn ocr_capture_error_none_fallbacks() {
        let no_err = || AdbResult {
            success: false,
            output: None,
            error: None,
        };

        // screencap fails with error=None → "screencap failed" fallback.
        // No framebuffer → via_screencap; screencap is the first shell call.
        {
            let _adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-ocr8")]);
            adb_shell_result_next("dev-ocr8", no_err());
            let r = OcrTool::new().execute(&json!({"serial": "dev-ocr8"})).await;
            assert!(!r.success);
            assert!(
                r.error
                    .as_deref()
                    .unwrap_or_default()
                    .contains("screencap failed"),
                "{:?}",
                r.error
            );
        }

        // pull fails with error=None → "pull failed" fallback (screencap ok).
        {
            let _adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-ocr9")]);
            adb_pull_result_next("dev-ocr9", no_err());
            let r = OcrTool::new().execute(&json!({"serial": "dev-ocr9"})).await;
            assert!(!r.success);
            assert!(
                r.error
                    .as_deref()
                    .unwrap_or_default()
                    .contains("pull failed"),
                "{:?}",
                r.error
            );
        }
    }

    /// The `fs::read`/decode error arms in `capture_screenshot_via_screencap`
    /// mirror the other screenshot tools: a pull override that reports success
    /// without creating the local file exercises the read arm, and garbage
    /// bytes seeded at the remote path exercise the decode arm.
    #[tokio::test]
    async fn ocr_capture_read_and_decode_failures() {
        // fs::read failure — pull "succeeds" but never writes local_tmp.
        // Each FakeAdb is scoped so the next `start_with` can take the lock.
        {
            let _adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-ocr6")]);
            adb_pull_result_next("dev-ocr6", AdbResult::ok("pulled"));
            let r = OcrTool::new().execute(&json!({"serial": "dev-ocr6"})).await;
            assert!(!r.success);
            assert!(
                r.error
                    .as_deref()
                    .unwrap_or_default()
                    .contains("read screenshot"),
                "{:?}",
                r.error
            );
        }

        // Decode failure — pull writes non-image bytes.
        {
            let adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-ocr7")]);
            adb.seed_file(remote_screenshot_path().as_str(), b"not-a-png".to_vec());
            let r = OcrTool::new().execute(&json!({"serial": "dev-ocr7"})).await;
            assert!(!r.success);
            assert!(
                r.error
                    .as_deref()
                    .unwrap_or_default()
                    .contains("decode screenshot"),
                "{:?}",
                r.error
            );
        }
    }

    #[tokio::test]
    async fn ocr_tesseract_spawn_failure_non_not_found() {
        // A *directory* named `tesseract` in PATH → spawn fails with a
        // non-NotFound io error → the "Failed to spawn tesseract" arm.
        let dir = std::env::temp_dir().join(format!("mcp-bad-tesseract-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("bad tesseract dir");
        std::fs::create_dir_all(dir.join(TESSERACT_EXE)).expect("tesseract dir entry");
        // EnvGuard before FakeAdb — canonical test-lock order is ENV -> FAKE.
        let mut env = EnvGuard::new();
        // PATH must contain ONLY the bad dir: the spawn search skips the
        // EACCES directory entry and would otherwise find a real
        // `tesseract` later in PATH on hosts that have one installed.
        env.set("PATH", dir.display().to_string());

        let adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-ocr5")]);
        // Framebuffer supplies the screenshot without shell/screencap.
        let mut rgba = vec![0u8; 4 * 4 * 4];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[255, 255, 255, 255]);
        }
        adb.set_framebuffer(4, 4, rgba);

        let r = OcrTool::new().execute(&json!({"serial": "dev-ocr5"})).await;
        assert!(!r.success);
        assert!(
            r.error.unwrap().contains("Failed to spawn tesseract"),
            "expected spawn error"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_tesseract_reports_missing_binary() {
        // An empty PATH → the spawn search finds no `tesseract` → the
        // `ErrorKind::NotFound` install-hint arm.
        let mut env = EnvGuard::new();
        env.set("PATH", "");
        let err = run_tesseract("whatever.png", "eng").unwrap_err();
        assert!(
            err.contains("tesseract binary not found"),
            "expected NotFound hint, got: {err}"
        );
    }

    #[test]
    fn remote_path_is_deterministic_under_test() {
        assert_eq!(
            remote_screenshot_path(),
            "/sdcard/mcp_ui_ocr_shot.png".to_string()
        );
    }
}
