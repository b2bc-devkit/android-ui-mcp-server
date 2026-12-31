//! Tests for all 32 `tools/ui/*` tool structs.
//!
//! Every tool is exercised through its `McpTool::execute` entry point against
//! `FakeAdb` (in-process ADB) and, where the persistent UiAutomator2 server is
//! required, a loopback HTTP mock plus the global `uia2_server::servers()`
//! registry. Tests use unique device serials so the global server registry
//! can never leak state into unrelated cases.

#![allow(
    clippy::significant_drop_tightening,
    reason = "FakeAdb/MockUia2 are RAII guards that must stay alive for the whole test"
)]

use super::*;
use crate::adb::{AdbResult, adb_pull_result_next, adb_shell_result_after, adb_shell_result_next};
use crate::testutil::{FakeAdb, FakeDevice, ShellReply};
use crate::tools::McpTool;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<hierarchy><node text="Hello" clickable="true" bounds="[0,0][10,10]"/><node text="Btn" bounds="[10,10][30,30]"/></hierarchy>"#;

/// FakeAdb with one ready device `dev-t`.
fn adb() -> FakeAdb {
    FakeAdb::start_with(vec![FakeDevice::ready("dev-t")])
}

/// Register the standard `uiautomator dump` reply for `dev-t`.
fn dump_rule(adb: &FakeAdb, xml: &str) {
    adb.on_shell(
        Some("dev-t"),
        "uiautomator dump",
        ShellReply::text(format!("dumped\n{xml}")),
    );
}

fn wait_until(timeout: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    cond()
}

/// Solid-colour PNG encoded as base64 — usable as a fake screenshot or
/// template image for the image tools.
fn png_b64(w: u32, h: u32, px: [u8; 4]) -> String {
    use base64::Engine as _;
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba(px));
    let dyn_img = image::DynamicImage::ImageRgba8(img);
    let mut buf = Vec::new();
    dyn_img
        .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        .unwrap();
    base64::engine::general_purpose::STANDARD.encode(&buf)
}

/// Loopback UiAutomator2 endpoint: `/status` ready, `POST /session` →
/// `sess-1`, `/source` → `source_xml`, `/screenshot` → `shot_b64`,
/// everything else → `{}`.
struct Ui2Mock {
    port: u16,
}

impl Ui2Mock {
    fn start(source_xml: &str, shot_b64: &str) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let source_xml = source_xml.to_string();
        let shot_b64 = shot_b64.to_string();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let (sx, sb) = (source_xml.clone(), shot_b64.clone());
                std::thread::spawn(move || {
                    use std::io::{Read, Write};
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 16384 {
                        match stream.read(&mut chunk) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => buf.extend_from_slice(&chunk[..n]),
                        }
                    }
                    let head = String::from_utf8_lossy(&buf);
                    let path = head
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("")
                        .to_string();
                    // Drain the request body before replying — closing the
                    // socket with unread body bytes makes Windows send RST,
                    // which can discard the response (flaky os error 10053).
                    let want_body = head
                        .lines()
                        .take_while(|l| !l.trim().is_empty())
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.trim()
                                .eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse::<usize>().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                    let header_end = buf
                        .windows(4)
                        .position(|w| w == b"\r\n\r\n")
                        .map_or(buf.len(), |p| p + 4);
                    while buf.len() < header_end + want_body && buf.len() < (1 << 20) {
                        match stream.read(&mut chunk) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => buf.extend_from_slice(&chunk[..n]),
                        }
                    }
                    let body = if path.contains("/source") {
                        serde_json::json!({"value": sx}).to_string()
                    } else if path.contains("/screenshot") {
                        format!(r#"{{"value":"{sb}"}}"#)
                    } else if path.contains("/status") {
                        r#"{"value":{"ready":true,"build":{"version":"10.6.6"}}}"#.to_string()
                    } else if path.contains("/session") && !path.contains("/source") {
                        r#"{"sessionId":"sess-1","value":{}}"#.to_string()
                    } else {
                        "{}".to_string()
                    };
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(reply.as_bytes());
                });
            }
        });
        Self { port }
    }

    fn addr(&self) -> std::net::SocketAddr {
        std::net::SocketAddr::from(([127, 0, 0, 1], self.port))
    }
}

/// Bring the GLOBAL UiAutomator2 registry up for `dev-shot` against `mock`,
/// returning the FakeAdb guard that must stay alive for the session.
/// Caller must `reconcile(&[])` afterwards to leave the registry clean.
fn shot_server(mock: &Ui2Mock) -> FakeAdb {
    let adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-shot")]);
    adb.on_shell(
        Some("dev-shot"),
        "getprop sys.boot_completed",
        ShellReply::text("1\n"),
    );
    adb.map_device_endpoint("tcp:6790", mock.addr());
    let servers = crate::ui::uia2_server::servers();
    servers.reconcile(&["dev-shot".to_string()]);
    assert!(wait_until(Duration::from_secs(15), || {
        servers
            .status("dev-shot")
            .is_some_and(|s| s.state == crate::ui::uia2_server::UiAutomatorState::Running)
    }));
    adb
}

fn shot_cleanup() {
    crate::ui::uia2_server::servers().reconcile(&[]);
}

// ---------------------------------------------------------------------------
// Metadata — every tool exposes name/description/schema.
// ---------------------------------------------------------------------------

#[test]
fn all_tools_expose_metadata() {
    let tools: Vec<Box<dyn McpTool>> = vec![
        Box::new(back::BackTool::new()),
        Box::new(clear_text::ClearTextTool::new()),
        Box::new(click::ClickTool::new()),
        Box::new(click_by_text::ClickByTextTool::new()),
        Box::new(dismiss_dialog::DismissDialogTool::new()),
        Box::new(find_by_image::FindByImageTool::new()),
        Box::new(find_elements::FindElementsTool::new()),
        Box::new(get_clickable_elements::GetClickableElementsTool::new()),
        Box::new(get_clipboard::GetClipboardTool::new()),
        Box::new(get_current_activity::GetCurrentActivityTool::new()),
        Box::new(get_device_info::GetDeviceInfoTool::new()),
        Box::new(get_element_bounds::GetElementBoundsTool::new()),
        Box::new(get_ui_tree::GetUiTreeTool::new()),
        Box::new(grant_permission::GrantPermissionTool::new()),
        Box::new(highlight_element::HighlightElementTool::new()),
        Box::new(home::HomeTool::new()),
        Box::new(input_text::InputTextTool::new()),
        Box::new(launch_app::LaunchAppTool::new()),
        Box::new(ocr::OcrTool::new()),
        Box::new(play_actions::PlayActionsTool::new()),
        Box::new(press_key::PressKeyTool::new()),
        Box::new(recent_apps::RecentAppsTool::new()),
        Box::new(record_actions::RecordActionsTool::new()),
        Box::new(rotate::RotateTool::new()),
        Box::new(screenshot_element::ScreenshotElementTool::new()),
        Box::new(screenshot_region::ScreenshotRegionTool::new()),
        Box::new(scroll_to::ScrollToTool::new()),
        Box::new(set_clipboard::SetClipboardTool::new()),
        Box::new(swipe::SwipeTool::new()),
        Box::new(wait_for_activity::WaitForActivityTool::new()),
        Box::new(wait_for_element::WaitForElementTool::new()),
        Box::new(webview::WebviewTool::new()),
    ];
    assert_eq!(tools.len(), 32);
    for tool in &tools {
        assert_ne!(tool.name(), "");
        assert!(tool.name().starts_with("ui_"));
        assert_ne!(tool.description(), "");
        let schema = tool.input_schema();
        assert_eq!(schema["type"], json!("object"));
        // definition() merges the three accessors.
        let def = tool.definition();
        assert_eq!(def.name, tool.name());
    }
}

// ---------------------------------------------------------------------------
// Simple bridge-backed tools (uniform AdbResult → ToolResult mapping).
// ---------------------------------------------------------------------------

#[tokio::test]
async fn back_home_recent_press_key_rotate_clipboard_clear() {
    let adb = adb();
    let serial = json!({"serial": "dev-t"});

    // Clipboard retrieval goes through the io.appium.settings flow — stub it
    // as installed and answering the broadcast with a base64 payload.
    adb.shell_text(
        "pm path io.appium.settings",
        "package:/data/app/io.appium.settings/base.apk\n",
    );
    adb.shell_text("getprop ro.build.version.sdk", "34\n");
    adb.shell_text("default_input_method", "com.google.ime/.LatinIme\n");
    adb.shell_text(
        "clipboard.get",
        "Broadcasting: Intent\nBroadcast completed: result=-1, data=\"aGk=\"\n",
    );

    for (tool_name, result) in [
        ("back", back::BackTool::new().execute(&serial).await),
        ("home", home::HomeTool::new().execute(&serial).await),
        (
            "recent",
            recent_apps::RecentAppsTool::new().execute(&serial).await,
        ),
        (
            "key",
            press_key::PressKeyTool::new()
                .execute(&json!({"keycode": "KEYCODE_ENTER", "serial": "dev-t"}))
                .await,
        ),
        (
            "rotate",
            rotate::RotateTool::new()
                .execute(&json!({"direction": "landscape", "serial": "dev-t"}))
                .await,
        ),
        (
            "clipget",
            get_clipboard::GetClipboardTool::new()
                .execute(&serial)
                .await,
        ),
        (
            "clear",
            clear_text::ClearTextTool::new().execute(&serial).await,
        ),
    ] {
        assert!(result.success, "{tool_name} failed: {:?}", result.error);
        assert_eq!(result.data["serial"], json!("dev-t"));
    }
    assert!(adb.saw_request("input keyevent KEYCODE_BACK"));
    assert!(adb.saw_request("input keyevent KEYCODE_HOME"));
    assert!(adb.saw_request("input keyevent KEYCODE_APP_SWITCH"));
    assert!(adb.saw_request("input keyevent KEYCODE_ENTER"));
    assert!(adb.saw_request("user_rotation 1"));
    assert!(adb.saw_request("clipboard.get"));
    assert!(adb.saw_request("KEYCODE_MOVE_END"));

    // Clipboard write without a running UiAutomator2 server fails honestly —
    // the legacy clipper broadcast reported success while doing nothing.
    let write = set_clipboard::SetClipboardTool::new()
        .execute(&json!({"text": "hi", "serial": "dev-t"}))
        .await;
    assert!(!write.success);
    assert!(write.error.unwrap().contains("UiAutomator2 server"));
}

#[tokio::test]
async fn required_arg_tools_reject_missing_args() {
    let cases: Vec<(&str, crate::tools::ToolResult)> = vec![
        (
            "click_by_text",
            click_by_text::ClickByTextTool::new()
                .execute(&json!({}))
                .await,
        ),
        (
            "input_text",
            input_text::InputTextTool::new().execute(&json!({})).await,
        ),
        (
            "set_clipboard",
            set_clipboard::SetClipboardTool::new()
                .execute(&json!({}))
                .await,
        ),
        (
            "press_key",
            press_key::PressKeyTool::new().execute(&json!({})).await,
        ),
        (
            "rotate",
            rotate::RotateTool::new().execute(&json!({})).await,
        ),
        (
            "launch_app",
            launch_app::LaunchAppTool::new().execute(&json!({})).await,
        ),
        (
            "find_elements",
            find_elements::FindElementsTool::new()
                .execute(&json!({}))
                .await,
        ),
        (
            "get_element_bounds",
            get_element_bounds::GetElementBoundsTool::new()
                .execute(&json!({}))
                .await,
        ),
        (
            "highlight_element",
            highlight_element::HighlightElementTool::new()
                .execute(&json!({}))
                .await,
        ),
        (
            "scroll_to",
            scroll_to::ScrollToTool::new().execute(&json!({})).await,
        ),
        (
            "screenshot_element",
            screenshot_element::ScreenshotElementTool::new()
                .execute(&json!({}))
                .await,
        ),
        (
            "wait_for_element",
            wait_for_element::WaitForElementTool::new()
                .execute(&json!({}))
                .await,
        ),
        (
            "wait_for_activity",
            wait_for_activity::WaitForActivityTool::new()
                .execute(&json!({}))
                .await,
        ),
    ];
    for (name, result) in &cases {
        assert!(!result.success, "{name} should fail: {result:?}");
        assert!(result.error.is_some(), "{name}: missing error");
    }
    // dismiss_dialog with no buttonText → default "OK" → runs click_by_text.
    let _adb = adb();
    dump_rule(&_adb, XML);
    let r = dismiss_dialog::DismissDialogTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    assert!(!r.success); // "OK" not in XML → Element not found by text
    assert!(r.error.unwrap().contains("not found"));
}

#[tokio::test]
async fn click_tool_covers_xpath_coords_and_validation() {
    let adb = adb();
    dump_rule(&adb, XML);
    let tool = click::ClickTool::new();

    // No args → error.
    let r = tool.execute(&json!({})).await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("xpath"));

    // Out-of-range (but finite) coords → i32 range error. Non-finite values
    // cannot be expressed in JSON (serde_json maps them to null), so the
    // `is_finite` guard is unreachable through `execute`.
    let r = tool.execute(&json!({"x": 1e300, "y": 0.0})).await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("i32 range"));

    // Coordinate tap → input tap.
    let r = tool
        .execute(&json!({"x": 42, "y": 43, "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(adb.saw_request("input tap 42 43"));
    assert_eq!(r.data["serial"], json!("dev-t"));

    // XPath click → element center.
    let r = tool
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(adb.saw_request("input tap 20 20"));

    // Missing element → failure result with data map.
    let r = tool
        .execute(&json!({"xpath": "//node[@text='Nope']"}))
        .await;
    assert!(!r.success);
    assert_eq!(r.data["success"], json!(false));
}

#[tokio::test]
async fn swipe_tool_validates_and_dispatches() {
    let adb = adb();
    let tool = swipe::SwipeTool::new();

    // Missing coords.
    let r = tool.execute(&json!({})).await;
    assert!(!r.success);

    // Out-of-i32-range coords → validation error.
    let r = tool
        .execute(&json!({"x1": 1e300, "y1": 0, "x2": 1, "y2": 1}))
        .await;
    assert!(!r.success);

    // Happy path.
    let r = tool
        .execute(&json!({
            "x1": 1, "y1": 2, "x2": 3, "y2": 4,
            "durationMs": 250, "serial": "dev-t"
        }))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(adb.saw_request("input swipe 1 2 3 4 250"));
}

#[tokio::test]
async fn text_and_key_and_launch_tools_dispatch() {
    let adb = adb();
    // input_text
    let r = input_text::InputTextTool::new()
        .execute(&json!({"text": "hello world", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(adb.saw_request("input text 'hello%sworld'"));

    // press_key invalid keycode → bridge error surfaces.
    let r = press_key::PressKeyTool::new()
        .execute(&json!({"keycode": "BAD;KEY", "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("Invalid keycode"));

    // launch_app invalid package.
    let r = launch_app::LaunchAppTool::new()
        .execute(&json!({"package": "bad;pkg", "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("Invalid package"));

    // launch_app happy path (monkey succeeds).
    adb.on_shell(
        Some("dev-t"),
        "monkey -p com.ok.app",
        ShellReply::text("Events injected: 1"),
    );
    let r = launch_app::LaunchAppTool::new()
        .execute(&json!({"package": "com.ok.app", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
}

#[tokio::test]
async fn rotate_validates_direction() {
    let adb = adb();
    let tool = rotate::RotateTool::new();
    let r = tool
        .execute(&json!({"direction": "sideways", "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("Invalid direction"));
    let r = tool
        .execute(&json!({"direction": "reverse-landscape", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(adb.saw_request("user_rotation 3"));
}

#[tokio::test]
async fn grant_permission_validates_and_dispatches() {
    let adb = adb();
    let tool = grant_permission::GrantPermissionTool::new();
    // Missing args.
    assert!(!tool.execute(&json!({})).await.success);
    assert!(!tool.execute(&json!({"package": "com.x"})).await.success);
    // Invalid package / permission.
    let r = tool
        .execute(&json!({"package": "bad;pkg", "permission": "android.permission.CAMERA"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("Invalid package"));
    let r = tool
        .execute(&json!({"package": "com.x", "permission": "bad perm"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("Invalid permission"));
    // Happy path.
    let r = tool
        .execute(&json!({
            "package": "com.x",
            "permission": "android.permission.CAMERA",
            "serial": "dev-t"
        }))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(adb.saw_request("pm grant com.x android.permission.CAMERA"));
}

#[tokio::test]
async fn activity_and_device_info_tools() {
    let adb = adb();
    adb.on_shell(
        Some("dev-t"),
        "dumpsys window",
        ShellReply::text("mCurrentFocus=Window{1 com.x/.Main}"),
    );
    adb.on_shell(
        Some("dev-t"),
        "getprop ro.product.model",
        ShellReply::text("Pixel\n"),
    );
    adb.on_shell(
        Some("dev-t"),
        "getprop ro.product.brand",
        ShellReply::text("google\n"),
    );
    adb.on_shell(
        Some("dev-t"),
        "getprop ro.build.version.release",
        ShellReply::text("15\n"),
    );
    adb.on_shell(
        Some("dev-t"),
        "getprop ro.build.version.sdk",
        ShellReply::text("35\n"),
    );
    adb.on_shell(
        Some("dev-t"),
        "getprop ro.product.manufacturer",
        ShellReply::text("Google\n"),
    );

    let r = get_current_activity::GetCurrentActivityTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    // `activity` is the whole trimmed mCurrentFocus/mFocusedApp line.
    assert!(
        r.data["activity"]
            .as_str()
            .unwrap()
            .contains("mCurrentFocus"),
        "{:?}",
        r.data
    );

    let r = get_device_info::GetDeviceInfoTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["info"]["ro.product.model"], json!("Pixel"));

    // wait_for_activity — matching output → found.
    let r = wait_for_activity::WaitForActivityTool::new()
        .execute(&json!({
            "activity": "com.x/.Main",
            "timeoutMs": 5_000,
            "serial": "dev-t"
        }))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["found"], json!(true));

    // wait_for_activity — no match → timeout error (short timeout).
    let r = wait_for_activity::WaitForActivityTool::new()
        .execute(&json!({
            "activity": "com.absent/.Nothing",
            "timeoutMs": 10,
            "serial": "dev-t"
        }))
        .await;
    assert!(!r.success);
    assert_eq!(r.data["found"], json!(false));
    assert!(r.data.get("lastOutput").is_some());
}

#[tokio::test]
async fn tree_and_element_query_tools() {
    let adb = adb();
    dump_rule(&adb, XML);

    // get_ui_tree → raw tree payload.
    let r = get_ui_tree::GetUiTreeTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(!r.raw.is_empty());

    // find_elements → bounds list.
    let r = find_elements::FindElementsTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["count"], json!(1));

    // get_clickable_elements → only clickable nodes.
    let r = get_clickable_elements::GetClickableElementsTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["count"], json!(1));

    // get_element_bounds.
    let r = get_element_bounds::GetElementBoundsTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["center"], json!([20, 20]));

    // highlight_element → same bounds payload.
    let r = highlight_element::HighlightElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(r.data.get("bounds").is_some());

    // Element-not-found paths.
    for (name, result) in [
        (
            "bounds",
            get_element_bounds::GetElementBoundsTool::new()
                .execute(&json!({"xpath": "//node[@text='X']", "serial": "dev-t"}))
                .await,
        ),
        (
            "highlight",
            highlight_element::HighlightElementTool::new()
                .execute(&json!({"xpath": "//node[@text='X']", "serial": "dev-t"}))
                .await,
        ),
        (
            "screenshot_element",
            screenshot_element::ScreenshotElementTool::new()
                .execute(&json!({"xpath": "//node[@text='X']", "serial": "dev-t"}))
                .await,
        ),
    ] {
        assert!(!result.success, "{name}: {:?}", result.error);
        assert!(result.error.unwrap().contains("not found"));
    }

    // No-bounds node → dedicated error.
    adb.clear_shell_rules();
    dump_rule(&adb, r#"<hierarchy><node text="Nb"/></hierarchy>"#);
    let r = get_element_bounds::GetElementBoundsTool::new()
        .execute(&json!({"xpath": "//node[@text='Nb']", "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("no bounds"));
    let r = highlight_element::HighlightElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Nb']", "serial": "dev-t"}))
        .await;
    assert!(!r.success);

    // Dump failure → error result.
    adb.clear_shell_rules();
    adb.on_shell(
        Some("dev-t"),
        "uiautomator dump",
        ShellReply::fail("no display"),
    );
    let r = get_ui_tree::GetUiTreeTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    assert!(!r.success);
}

#[tokio::test]
async fn click_by_text_and_scroll_to_and_wait_for_element() {
    let adb = adb();
    dump_rule(&adb, XML);
    adb.on_shell(
        Some("dev-t"),
        "wm size",
        ShellReply::text("Physical size: 720x1280\n"),
    );

    // click_by_text success + missing.
    let r = click_by_text::ClickByTextTool::new()
        .execute(&json!({"text": "Btn", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(adb.saw_request("input tap 20 20"));
    let r = click_by_text::ClickByTextTool::new()
        .execute(&json!({"text": "Nope", "serial": "dev-t"}))
        .await;
    assert!(!r.success);

    // dismiss_dialog with explicit text.
    let r = dismiss_dialog::DismissDialogTool::new()
        .execute(&json!({"buttonText": "Btn", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);

    // scroll_to — element already present → fast success.
    let r = scroll_to::ScrollToTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(r.data["output"].as_str().unwrap().contains("Element found"));

    // wait_for_element — found.
    let r = wait_for_element::WaitForElementTool::new()
        .execute(&json!({
            "xpath": "//node[@text='Btn']",
            "timeoutMs": 5_000,
            "serial": "dev-t"
        }))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["text"], json!("Btn"));

    // wait_for_element — timeout.
    let r = wait_for_element::WaitForElementTool::new()
        .execute(&json!({
            "xpath": "//node[@text='Missing']",
            "timeoutMs": 1,
            "serial": "dev-t"
        }))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("not found"));
}

#[tokio::test]
async fn play_actions_and_record_actions() {
    let adb = adb();
    dump_rule(&adb, XML);

    // Validation errors.
    let tool = play_actions::PlayActionsTool::new();
    assert!(!tool.execute(&json!({})).await.success);
    assert!(!tool.execute(&json!({"actions": []})).await.success);

    // Mixed action types — click by coords, swipe, input, wait, unknown.
    let r = tool
        .execute(&json!({
            "actions": [
                {"type": "click", "x": 5, "y": 6},
                {"type": "swipe", "x1": 0, "y1": 0, "x2": 9, "y2": 9, "durationMs": 100},
                {"type": "input", "text": "hi"},
                {"type": "wait", "durationMs": 1},
                {"type": "bogus"},
                {"type": "click"},
                {"type": "click", "x": f64::NAN, "y": 1},
                {"type": "swipe", "x1": 0},
                {"type": "input"}
            ],
            "serial": "dev-t"
        }))
        .await;
    assert!(!r.success); // bogus/invalid actions → all_success false
    assert_eq!(r.data["actionCount"], json!(9));
    let results = r.data["results"].as_array().unwrap();
    assert_eq!(results.len(), 9);
    assert_eq!(results[4]["success"], json!(false));
    assert!(results[4]["error"].as_str().unwrap().contains("Unknown"));

    // All-success run.
    let r = tool
        .execute(&json!({
            "actions": [
                {"type": "click", "xpath": "//node[@text='Btn']"},
                {"type": "wait", "durationMs": 1}
            ],
            "serial": "dev-t"
        }))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["success"], json!(true));

    // record_actions → static success payload.
    let r = record_actions::RecordActionsTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    assert!(r.success);
    assert_eq!(r.data["recording"], json!(false));
}

// ---------------------------------------------------------------------------
// Screenshot / image / OCR tools — need the persistent server (valid PNG).
// ---------------------------------------------------------------------------

const SHOT_PNG: [u8; 4] = [200, 30, 30, 255];
const TMPL_PNG: [u8; 4] = [200, 30, 30, 255];

#[tokio::test]
async fn screenshot_region_and_element_via_server() {
    let shot_b64 = png_b64(64, 64, SHOT_PNG);
    let mock = Ui2Mock::start(
        r#"<hierarchy><node text="El" bounds="[8,8][24,24]"/></hierarchy>"#,
        &shot_b64,
    );
    let adb = shot_server(&mock);

    // screenshot_region — happy path + validation.
    let tool = screenshot_region::ScreenshotRegionTool::new();
    let r = tool
        .execute(&json!({"x": 0, "y": 0, "width": 32, "height": 32, "serial": "dev-shot"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["mimeType"], json!("image/png"));
    assert!(r.data["base64"].as_str().unwrap().len() > 100);
    assert!(
        !tool
            .execute(&json!({"x": 0, "y": 0, "width": 32}))
            .await
            .success
    );
    assert!(
        !tool
            .execute(&json!({"x": 0, "y": 0, "width": -5, "height": 32}))
            .await
            .success
    );
    assert!(
        !tool
            .execute(&json!({"x": f64::NAN, "y": 0, "width": 32, "height": 32}))
            .await
            .success
    );
    // Region fully outside → empty crop error.
    let r = tool
        .execute(&json!({"x": 500, "y": 500, "width": 10, "height": 10, "serial": "dev-shot"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("outside"));

    // screenshot_element — element bounds → cropped PNG.
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='El']", "serial": "dev-shot"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["bounds"], json!([[8, 8], [24, 24]]));
    assert_eq!(r.data["width"], json!(16));
    assert_eq!(r.data["height"], json!(16));

    shot_cleanup();
    drop(adb);
}

#[tokio::test]
async fn find_by_image_matches_template() {
    let shot_b64 = png_b64(32, 32, SHOT_PNG);
    let tmpl_b64 = png_b64(4, 4, TMPL_PNG);
    let mock = Ui2Mock::start("<hierarchy/>", &shot_b64);
    let _adb = shot_server(&mock);

    let tool = find_by_image::FindByImageTool::new();
    // Missing template.
    assert!(!tool.execute(&json!({})).await.success);
    // Bad base64.
    let r = tool
        .execute(&json!({"templateBase64": "!!!", "serial": "dev-shot"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("base64"));
    // Valid base64 but not an image.
    let r = tool
        .execute(&json!({
            "templateBase64": "aGVsbG8=",
            "serial": "dev-shot"
        }))
        .await;
    assert!(!r.success);
    // Template larger than screenshot → error.
    let big = png_b64(64, 64, TMPL_PNG);
    let r = tool
        .execute(&json!({"templateBase64": big, "serial": "dev-shot"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("larger"));
    // Real match — identical pixels → confidence 1.0 ≥ threshold.
    let r = tool
        .execute(&json!({
            "templateBase64": tmpl_b64,
            "threshold": 0.5,
            "serial": "dev-shot"
        }))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["found"], json!(true));
    assert_eq!(r.data["x"], json!(0));
    assert_eq!(r.data["y"], json!(0));
    assert_eq!(r.data["confidence"], json!(1.0));

    shot_cleanup();
}

#[tokio::test]
async fn ocr_tool_reaches_tesseract_boundary() {
    let adb = adb();
    // Framebuffer path supplies the screenshot without any server.
    let mut rgba = vec![0u8; 8 * 8 * 4];
    for px in rgba.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&[255, 255, 255, 255]);
    }
    adb.set_framebuffer(8, 8, rgba);

    let r = ocr::OcrTool::new()
        .execute(&json!({"serial": "dev-t", "language": "eng"}))
        .await;
    // Tesseract is an external binary — absent on most CI hosts → error;
    // present → success. Either way the capture/crop/temp-file lines ran.
    if r.success {
        assert!(r.data.get("text").is_some());
    } else {
        assert!(r.error.is_some());
    }

    // Invalid language rejected before capture.
    let r = ocr::OcrTool::new()
        .execute(&json!({"language": "bad lang!"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("Invalid language"));
}

// ---------------------------------------------------------------------------
// webview tool — command dispatch + validation; session commands fail
// cleanly when no WebView session exists.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn webview_tool_dispatch_and_validation() {
    let tool = webview::WebviewTool::new();

    // Missing command.
    assert!(!tool.execute(&json!({})).await.success);
    // Unknown command.
    let r = tool.execute(&json!({"command": "bogus"})).await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("Unknown"));

    // list → enumerates debuggable webviews (empty on FakeAdb).
    let r = tool
        .execute(&json!({"command": "list", "serial": "dev-t"}))
        .await;
    // list_webviews may succeed with [] or fail without a device — accept
    // either, the dispatch lines are what matter.
    let _ = r;

    // disconnect → tears down (no-op success when nothing connected).
    let r = tool.execute(&json!({"command": "disconnect"})).await;
    let _ = r;

    // Commands missing their required arg → "X is required".
    for (command, args) in [
        ("querySelector", json!({"command": "querySelector"})),
        ("click", json!({"command": "click"})),
        ("type", json!({"command": "type"})),
        ("evaluate", json!({"command": "evaluate"})),
        ("getText", json!({"command": "getText"})),
        ("findByText", json!({"command": "findByText"})),
        ("navigate", json!({"command": "navigate"})),
    ] {
        let r = tool.execute(&args).await;
        assert!(!r.success, "{command} missing arg should fail");
        assert!(r.error.is_some(), "{command}: no error");
    }

    // Commands with args but no active session → session error (not success).
    for args in [
        json!({"command": "querySelector", "selector": "#a"}),
        json!({"command": "click", "selector": "#a"}),
        json!({"command": "type", "selector": "#a", "text": "hi"}),
        json!({"command": "evaluate", "script": "1+1"}),
        json!({"command": "getText", "selector": "#a"}),
        json!({"command": "findByText", "text": "hi"}),
        json!({"command": "screenshot"}),
        json!({"command": "getSource"}),
        json!({"command": "navigate", "url": "https://x"}),
        json!({"command": "getConsoleLog"}),
        json!({"command": "clearConsoleLog"}),
        json!({"command": "connect", "packageName": "com.x"}),
    ] {
        let r = tool.execute(&args).await;
        // With no WebView session these must not succeed.
        assert!(!r.success, "args {args} unexpectedly succeeded");
    }
}

/// `register_all` wires every one of the 32 UI tools into a registry.
#[test]
fn register_all_registers_all_32_ui_tools() {
    let mut registry = ToolRegistry::new();
    super::register_all(&mut registry);
    for name in [
        "ui_back",
        "ui_clear_text",
        "ui_click",
        "ui_click_by_text",
        "ui_dismiss_dialog",
        "ui_find_by_image",
        "ui_find_elements",
        "ui_get_clickable_elements",
        "ui_get_clipboard",
        "ui_get_current_activity",
        "ui_get_device_info",
        "ui_get_element_bounds",
        "ui_get_ui_tree",
        "ui_grant_permission",
        "ui_highlight_element",
        "ui_home",
        "ui_input_text",
        "ui_launch_app",
        "ui_ocr",
        "ui_play_actions",
        "ui_press_key",
        "ui_recent_apps",
        "ui_record_actions",
        "ui_rotate",
        "ui_screenshot_element",
        "ui_screenshot_region",
        "ui_scroll_to",
        "ui_set_clipboard",
        "ui_swipe",
        "ui_wait_for_activity",
        "ui_wait_for_element",
        "ui_webview",
    ] {
        assert!(registry.definition(name).is_some(), "missing tool {name}");
    }
}

// ---------------------------------------------------------------------------
// Screencap+pull fallback paths — deterministic remote paths seeded into
// FakeAdb's sync filesystem (see `remote_screenshot_path` cfg(test) seams).
// ---------------------------------------------------------------------------

/// PNG bytes (64x64) for seeding `seed_file` pulls.
fn png_bytes(w: u32, h: u32, px: [u8; 4]) -> Vec<u8> {
    let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(w, h, image::Rgba(px)));
    let mut buf = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        .unwrap();
    buf
}

#[tokio::test]
async fn screenshot_region_and_element_screencap_fallback() {
    let adb = adb();
    dump_rule(&adb, XML);
    let png = png_bytes(64, 64, [10, 200, 10, 255]);
    adb.seed_file("/sdcard/mcp_ui_region_shot.png", png.clone());
    adb.seed_file("/sdcard/mcp_ui_element_shot.png", png);

    // screenshot_region → pull fallback → cropped PNG + serial echo.
    let r = screenshot_region::ScreenshotRegionTool::new()
        .execute(&json!({"x": 4, "y": 4, "width": 16, "height": 16, "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["mimeType"], json!("image/png"));
    assert_eq!(r.data["serial"], json!("dev-t"));
    assert_eq!(r.data["region"]["width"], json!(16));
    assert!(adb.saw_request("screencap"));
    assert!(adb.saw_request("rm -f /sdcard/mcp_ui_region_shot.png"));

    // screenshot_element → dump + pull fallback → bounds crop.
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["bounds"], json!([[10, 10], [30, 30]]));
    assert_eq!(r.data["width"], json!(20));
    assert_eq!(r.data["height"], json!(20));
}

#[tokio::test]
async fn screenshot_capture_error_arms() {
    let adb = adb();
    dump_rule(&adb, XML);

    // screencap shell fails → capture error (no seeded file needed).
    adb.on_shell(Some("dev-t"), "screencap", ShellReply::fail("no display"));
    let r = screenshot_region::ScreenshotRegionTool::new()
        .execute(&json!({"x": 0, "y": 0, "width": 4, "height": 4, "serial": "dev-t"}))
        .await;
    assert!(!r.success);

    // Pull fails (file absent from fake fs) → pull error arm.
    adb.clear_shell_rules();
    dump_rule(&adb, XML);
    let r = screenshot_region::ScreenshotRegionTool::new()
        .execute(&json!({"x": 0, "y": 0, "width": 4, "height": 4, "serial": "dev-t"}))
        .await;
    assert!(!r.success);

    // Seeded garbage → pull ok, decode fails.
    adb.seed_file("/sdcard/mcp_ui_region_shot.png", b"not-a-png".to_vec());
    adb.seed_file("/sdcard/mcp_ui_element_shot.png", b"not-a-png".to_vec());
    adb.seed_file(
        "/sdcard/mcp_ui_find_by_image_shot.png",
        b"not-a-png".to_vec(),
    );
    let r = screenshot_region::ScreenshotRegionTool::new()
        .execute(&json!({"x": 0, "y": 0, "width": 4, "height": 4, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("decode"));

    // screenshot_element: element without bounds → dedicated error before
    // capture is even attempted.
    adb.clear_shell_rules();
    dump_rule(&adb, r#"<hierarchy><node text="Nb"/></hierarchy>"#);
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Nb']", "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("no bounds"));

    // screenshot_element: bounds outside the image → empty crop error.
    adb.clear_shell_rules();
    dump_rule(
        &adb,
        r#"<hierarchy><node text="Far" bounds="[500,500][600,600]"/></hierarchy>"#,
    );
    adb.seed_file(
        "/sdcard/mcp_ui_element_shot.png",
        png_bytes(64, 64, [1, 2, 3, 255]),
    );
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Far']", "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("empty crop"));
}

/// `fs::read` of the pulled screenshot cannot fail on the real path (pull
/// creates the file first), so the read-error arm is exercised by arming the
/// pull override to report success *without* creating the local file. The
/// decode-error arm is exercised by seeding the remote path with garbage so
/// `image::load_from_memory` rejects it. Both arms exist in each tool's
/// `capture_screenshot` helper.
#[tokio::test]
async fn screenshot_capture_read_and_decode_failures() {
    let adb = adb();
    dump_rule(&adb, XML);
    let template = png_b64(8, 8, [1, 2, 3, 255]);

    // --- fs::read failure (pull override: success, but no local file). ---
    adb_pull_result_next("dev-t", AdbResult::ok("pulled"));
    let r = find_by_image::FindByImageTool::new()
        .execute(&json!({"templateBase64": template, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("read screenshot"),
        "{:?}",
        r.error
    );

    adb_pull_result_next("dev-t", AdbResult::ok("pulled"));
    let r = screenshot_region::ScreenshotRegionTool::new()
        .execute(&json!({"x": 0, "y": 0, "width": 4, "height": 4, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("read screenshot"),
        "{:?}",
        r.error
    );

    adb_pull_result_next("dev-t", AdbResult::ok("pulled"));
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("read screenshot"),
        "{:?}",
        r.error
    );

    // --- decode failure (garbage bytes pulled → load_from_memory rejects). ---
    adb.seed_file(
        "/sdcard/mcp_ui_find_by_image_shot.png",
        b"not-a-png".to_vec(),
    );
    adb.seed_file("/sdcard/mcp_ui_region_shot.png", b"not-a-png".to_vec());
    adb.seed_file("/sdcard/mcp_ui_element_shot.png", b"not-a-png".to_vec());

    let r = find_by_image::FindByImageTool::new()
        .execute(&json!({"templateBase64": template, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("decode screenshot"),
        "{:?}",
        r.error
    );

    let r = screenshot_region::ScreenshotRegionTool::new()
        .execute(&json!({"x": 0, "y": 0, "width": 4, "height": 4, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("decode screenshot"),
        "{:?}",
        r.error
    );

    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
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

/// `error: None` `AdbResult`s are unreachable through the real protocol — the
/// tools must still surface a fallback message via `unwrap_or_else`. The shell
/// and pull result overrides inject such results to cover those cold closures.
#[tokio::test]
async fn screenshot_capture_error_none_fallbacks() {
    let adb = adb();
    dump_rule(&adb, XML);
    let template = png_b64(8, 8, [1, 2, 3, 255]);
    let no_err = || AdbResult {
        success: false,
        output: None,
        error: None,
    };

    // screencap fails with error=None → "screencap failed" fallback.
    // find_by_image + screenshot_region: screencap is the first shell call.
    adb_shell_result_next("dev-t", no_err());
    let r = find_by_image::FindByImageTool::new()
        .execute(&json!({"templateBase64": template, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("screencap failed"),
        "{:?}",
        r.error
    );

    adb_shell_result_next("dev-t", no_err());
    let r = screenshot_region::ScreenshotRegionTool::new()
        .execute(&json!({"x": 0, "y": 0, "width": 4, "height": 4, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("screencap failed"),
        "{:?}",
        r.error
    );

    // screenshot_element: dump is the first shell call, screencap the second.
    adb_shell_result_after("dev-t", 1, no_err());
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("screencap failed"),
        "{:?}",
        r.error
    );

    // pull fails with error=None → "pull failed" fallback (screencap succeeds).
    adb_pull_result_next("dev-t", no_err());
    let r = find_by_image::FindByImageTool::new()
        .execute(&json!({"templateBase64": template, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("pull failed"),
        "{:?}",
        r.error
    );

    adb_pull_result_next("dev-t", no_err());
    let r = screenshot_region::ScreenshotRegionTool::new()
        .execute(&json!({"x": 0, "y": 0, "width": 4, "height": 4, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(
        r.error
            .as_deref()
            .unwrap_or_default()
            .contains("pull failed"),
        "{:?}",
        r.error
    );

    adb_pull_result_next("dev-t", no_err());
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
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

#[tokio::test]
async fn find_by_image_fallback_and_below_threshold() {
    let adb = adb();
    // 32x32 solid screenshot + a DIFFERENT-colour 8x8 template → SSD high →
    // confidence ~0 → found=false with the not-found message.
    adb.seed_file(
        "/sdcard/mcp_ui_find_by_image_shot.png",
        png_bytes(32, 32, [200, 30, 30, 255]),
    );
    let tool = find_by_image::FindByImageTool::new();
    let other = png_b64(8, 8, [0, 0, 255, 255]);
    let r = tool
        .execute(&json!({
            "templateBase64": other,
            "threshold": 0.9,
            "serial": "dev-t"
        }))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["found"], json!(false));
    assert!(r.data["message"].as_str().unwrap().contains("not found"));
    assert_eq!(r.data["serial"], json!("dev-t"));

    // Matching template via the pull fallback → found.
    let same = png_b64(8, 8, [200, 30, 30, 255]);
    let r = tool
        .execute(&json!({
            "templateBase64": same,
            "threshold": 0.5,
            "serial": "dev-t"
        }))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["found"], json!(true));
    assert_eq!(r.data["confidence"], json!(1.0));

    // screencap failure → capture error.
    adb.on_shell(Some("dev-t"), "screencap", ShellReply::fail("dead"));
    let r = tool
        .execute(&json!({"templateBase64": same, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
}

// ---------------------------------------------------------------------------
// AdbManager::new failure → UiAutomatorBridge::new error arms.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn tools_surface_bridge_construction_failure() {
    let _adb = adb(); // holds fake_adb_lock + addr override
    // `adb_new_fail_next` fails only the next AdbManager::new, so re-arm it
    // before every tool call.
    crate::adb::adb_new_fail_next();
    let r = wait_for_activity::WaitForActivityTool::new()
        .execute(&json!({"activity": "x", "serial": "dev-t"}))
        .await;
    crate::adb::adb_new_hook_clear();
    assert!(!r.success, "expected bridge failure: {r:?}");

    crate::adb::adb_new_fail_next();
    let r = get_current_activity::GetCurrentActivityTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    crate::adb::adb_new_hook_clear();
    assert!(!r.success, "expected bridge failure: {r:?}");

    crate::adb::adb_new_fail_next();
    let r = scroll_to::ScrollToTool::new()
        .execute(&json!({"xpath": "//n", "serial": "dev-t"}))
        .await;
    crate::adb::adb_new_hook_clear();
    assert!(!r.success, "expected bridge failure: {r:?}");

    crate::adb::adb_new_fail_next();
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//n", "serial": "dev-t"}))
        .await;
    crate::adb::adb_new_hook_clear();
    assert!(!r.success, "expected bridge failure: {r:?}");
}

// ---------------------------------------------------------------------------
// ui_webview — session-backed commands through TestSession + real connect.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn webview_tool_session_commands_succeed() {
    use crate::webview::testkit::{CdpReply, TestSession};
    // TestSession::with_rules holds the session-test lock for its lifetime —
    // acquiring session_test_guard() here too would deadlock the mutex.
    let session = TestSession::with_rules(&[
        // ensure_payload version probe.
        ("1.0.0-rust", CdpReply::eval_string("payload ok")),
        // click / fill check `value == true`; order matters — these needles
        // must precede the generic "querySelector(" rule.
        ("el.click()", CdpReply::eval_bool(true)),
        ("el.value", CdpReply::eval_bool(true)),
        ("getText(", CdpReply::eval_string("hello text")),
        (
            "querySelector(",
            CdpReply::eval_value(json!({"tag": "div"})),
        ),
        (
            "findme-text",
            CdpReply::eval_string(r#"[{"tag":"div","text":"findme-text"}]"#),
        ),
        (
            "captureScreenshot",
            CdpReply::Result(json!({"data": "c2hvdA=="})),
        ),
        (
            "outerHTML",
            CdpReply::eval_string("<html><body>x</body></html>"),
        ),
        ("example.com", CdpReply::eval_value(json!(null))),
        (
            "getConsoleLogs",
            CdpReply::eval_value(json!([{"m": 1}, {"m": 2}, {"m": 3}])),
        ),
        ("clearConsoleLogs", CdpReply::eval_value(json!(null))),
        ("21*2", CdpReply::eval_value(json!(42))),
    ])
    .await;
    let tool = webview::WebviewTool::new();

    let cases: Vec<(&str, Value)> = vec![
        (
            "querySelector",
            json!({"command": "querySelector", "selector": "#qs"}),
        ),
        ("click", json!({"command": "click", "selector": "#clk"})),
        (
            "type",
            json!({"command": "type", "selector": "#typ", "text": "hi"}),
        ),
        ("evaluate", json!({"command": "evaluate", "script": "21*2"})),
        ("getText", json!({"command": "getText", "selector": "#txt"})),
        (
            "findByText",
            json!({"command": "findByText", "text": "findme-text"}),
        ),
        ("screenshot", json!({"command": "screenshot"})),
        ("getSource", json!({"command": "getSource"})),
        (
            "navigate",
            json!({"command": "navigate", "url": "https://example.com"}),
        ),
        (
            "getConsoleLog",
            json!({"command": "getConsoleLog", "limit": 2}),
        ),
        ("clearConsoleLog", json!({"command": "clearConsoleLog"})),
    ];
    for (name, args) in &cases {
        let r = tool.execute(args).await;
        assert!(r.success, "{name} failed: {:?}", r.error);
        assert_eq!(r.data["success"], json!(true), "{name}");
    }
    // Spot-check shaped results.
    let r = tool
        .execute(&json!({"command": "findByText", "text": "findme-text"}))
        .await;
    assert_eq!(r.data["result"].as_array().unwrap().len(), 1);
    let r = tool
        .execute(&json!({"command": "getConsoleLog", "limit": 2}))
        .await;
    assert_eq!(r.data["result"].as_array().unwrap().len(), 2);
    let r = tool
        .execute(&json!({"command": "navigate", "url": "https://example.com"}))
        .await;
    assert_eq!(r.data["result"]["navigated"], json!("https://example.com"));
    let r = tool.execute(&json!({"command": "clearConsoleLog"})).await;
    assert_eq!(r.data["result"]["cleared"], json!(true));

    session.disconnect().await;
}

#[tokio::test]
async fn webview_tool_connect_list_and_disconnect() {
    use crate::webview::testkit::{FakeCdp, session_test_guard};

    fn unix_line(socket: &str) -> String {
        format!("0000000000000000: 00000002 00000000 00010000 0001 01 12345 @{socket}\n")
    }
    let _sg = session_test_guard().await;
    let adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-wv")]);
    adb.on_shell(
        None,
        "grep webview",
        ShellReply::text(unix_line("com.example.app_devtools_remote")),
    );
    let cdp = FakeCdp::start().await;
    adb.map_device_endpoint("localabstract:com.example.app_devtools_remote", cdp.addr());

    let tool = webview::WebviewTool::new();
    // list → parses the advertised socket into one WebViewInfo.
    let r = tool
        .execute(&json!({"command": "list", "serial": "dev-wv"}))
        .await;
    assert!(r.success, "list failed: {:?}", r.error);
    assert_eq!(r.data["webviews"].as_array().unwrap().len(), 1);
    assert_eq!(
        r.data["webviews"][0]["packageName"],
        json!("com.example.app")
    );

    // connect → full discovery + forward + CDP handshake.
    let r = tool
        .execute(&json!({
            "command": "connect",
            "serial": "dev-wv",
            "packageName": "com.example.app"
        }))
        .await;
    assert!(r.success, "connect failed: {:?}", r.error);
    assert_eq!(r.data["connectedPackage"], json!("com.example.app"));

    // disconnect → tears the session down.
    let r = tool.execute(&json!({"command": "disconnect"})).await;
    assert!(r.success, "disconnect failed: {:?}", r.error);
    assert_eq!(r.data["message"], json!("Disconnected from WebView"));
}

// ---------------------------------------------------------------------------
// spawn_blocking join-error arms — a panic inside the blocking closure
// surfaces as `JoinError` and hits the `unwrap_or_else` fallbacks.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn blocking_tools_surface_join_errors() {
    let _adb = adb();

    // wait_for_activity — panic inside wait_for_activity_blocking.
    crate::adb::adb_shell_panic_next();
    let r = wait_for_activity::WaitForActivityTool::new()
        .execute(&json!({"activity": "x", "timeoutMs": 100, "serial": "dev-t"}))
        .await;
    crate::adb::adb_shell_panic_clear();
    assert!(!r.success, "expected join error: {r:?}");
    assert!(r.error.unwrap().contains("spawn_blocking join error"));

    // get_current_activity — same arm.
    crate::adb::adb_shell_panic_next();
    let r = get_current_activity::GetCurrentActivityTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    crate::adb::adb_shell_panic_clear();
    assert!(!r.success, "expected join error: {r:?}");
    assert!(r.error.unwrap().contains("spawn_blocking join error"));

    // scroll_to — same arm (the panic fires inside `wm size` shell).
    crate::adb::adb_shell_panic_next();
    let r = scroll_to::ScrollToTool::new()
        .execute(&json!({"xpath": "//n", "serial": "dev-t"}))
        .await;
    crate::adb::adb_shell_panic_clear();
    assert!(!r.success, "expected join error: {r:?}");
    assert!(r.error.unwrap().contains("spawn_blocking join error"));
}

#[tokio::test]
async fn get_current_activity_scans_all_output_lines() {
    let adb = adb();

    // No mCurrentFocus/mFocusedApp line at all — `activity` stays absent and
    // every line hits the find_map `None` arm.
    adb.on_shell(
        Some("dev-t"),
        "dumpsys window",
        ShellReply::text("noise one\nnoise two\n"),
    );
    let r = get_current_activity::GetCurrentActivityTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert!(r.data.get("activity").is_none(), "{:?}", r.data);

    // A matching line after non-matching ones — the trimmed match is picked.
    adb.clear_shell_rules();
    adb.on_shell(
        Some("dev-t"),
        "dumpsys window",
        ShellReply::text("noise\nmFocusedApp=Window{9 com.z/.Main}\n"),
    );
    let r = get_current_activity::GetCurrentActivityTool::new()
        .execute(&json!({"serial": "dev-t"}))
        .await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(
        r.data["activity"],
        json!("mFocusedApp=Window{9 com.z/.Main}")
    );
}

#[tokio::test]
async fn wait_for_activity_surfaces_poll_failures_and_timeout() {
    let adb = adb();
    // dumpsys always fails — every poll reports success=false, exercising the
    // guard's false edge plus the deadline-not-reached and sleep edges over
    // several loop iterations before the timeout error.
    adb.on_shell(Some("dev-t"), "dumpsys window", ShellReply::fail("wedged"));
    let r = wait_for_activity::WaitForActivityTool::new()
        .execute(&json!({
            "activity": "com.absent/.Nothing",
            "timeoutMs": 1_200,
            "serial": "dev-t"
        }))
        .await;
    assert!(!r.success, "expected timeout: {r:?}");
    assert!(r.error.unwrap().contains("not found"));
    assert_eq!(r.data["found"], json!(false));
}

#[tokio::test]
async fn screenshot_element_capture_error_arms() {
    let adb = adb();
    dump_rule(&adb, XML); // Btn bounds [10,10][30,30]

    // screencap fails — capture error arm before any pull is attempted.
    adb.on_shell(Some("dev-t"), "screencap", ShellReply::fail("no display"));
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(!r.success);

    // Pull fails — the remote file was never seeded into the fake fs.
    adb.clear_shell_rules();
    dump_rule(&adb, XML);
    let r = screenshot_element::ScreenshotElementTool::new()
        .execute(&json!({"xpath": "//node[@text='Btn']", "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(r.error.is_some());
}

#[tokio::test]
async fn find_by_image_pull_failure_surfaces_error() {
    let _adb = adb();
    // screencap succeeds but the remote file was never seeded — pull fails and
    // the local-cleanup + remote-rm arm runs.
    let tmpl = png_b64(4, 4, TMPL_PNG);
    let r = find_by_image::FindByImageTool::new()
        .execute(&json!({"templateBase64": tmpl, "serial": "dev-t"}))
        .await;
    assert!(!r.success);
    assert!(r.error.unwrap().contains("pull"));
}

// ---------------------------------------------------------------------------
// ui_webview error edges — cmd_list/cmd_disconnect Err arms and the
// non-array getConsoleLog passthrough.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn webview_tool_list_and_consolelog_edges() {
    use crate::webview::testkit::{CdpReply, TestSession};
    let tool = webview::WebviewTool::new();

    // list — AdbManager::new failure surfaces as a tool error.
    crate::adb::adb_new_fail_next();
    let r = tool
        .execute(&json!({"command": "list", "serial": "dev-wv"}))
        .await;
    crate::adb::adb_new_hook_clear();
    assert!(!r.success, "expected list failure: {r:?}");

    // getConsoleLog returning a non-array payload hits the passthrough arm.
    let session = TestSession::with_rules(&[
        // ensure_payload version probe.
        ("1.0.0-rust", CdpReply::eval_string("payload ok")),
        (
            "getConsoleLogs",
            CdpReply::eval_value(json!({"entries": "odd"})),
        ),
    ])
    .await;
    let r = tool.execute(&json!({"command": "getConsoleLog"})).await;
    assert!(r.success, "{:?}", r.error);
    assert_eq!(r.data["result"], json!({"entries": "odd"}));
    session.disconnect().await;
}

#[tokio::test]
async fn webview_tool_disconnect_error_path() {
    use crate::webview::testkit::session_test_guard;
    let _sg = session_test_guard().await;
    let tool = webview::WebviewTool::new();
    crate::webview::FORCE_DISCONNECT_FAILURE.store(true, std::sync::atomic::Ordering::SeqCst);
    let r = tool.execute(&json!({"command": "disconnect"})).await;
    assert!(!r.success, "expected disconnect failure: {r:?}");
}
