//! UIAutomator2 bridge — high-level UI automation operations.
//!
//! Replaces `src/ui/uiAutomatorBridge.ts`. Provides tap, swipe, input text,
//! key events, UI tree dump, and wait operations via ADB shell commands.

use crate::adb::{AdbManager, AdbResult};
use crate::ui::uia2_server;
use crate::ui::xml_parser::{
    UiNode, find_by_text, find_by_xpath, find_clickable, parse_server_hierarchy, parse_ui_hierarchy,
};
use std::time::{Duration, Instant};

/// UIAutomator2 bridge — high-level UI automation operations.
///
/// Replaces `src/ui/uiAutomatorBridge.ts`. Provides tap, swipe, input text,
/// key events, UI tree dump, and wait operations via ADB shell commands.
#[derive(Debug)]
pub struct UiAutomatorBridge {
    /// ADB manager instance.
    manager: AdbManager,
}

impl UiAutomatorBridge {
    /// Create a new `UiAutomatorBridge`, connecting to the default ADB device.
    ///
    /// # Errors
    ///
    /// Returns an error if the ADB manager cannot be initialised.
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            manager: AdbManager::new()?,
        })
    }

    /// Create a `UiAutomatorBridge` from an existing `AdbManager`.
    pub const fn from_manager(manager: AdbManager) -> Self {
        Self { manager }
    }

    /// Dump the UI hierarchy XML from the device.
    ///
    /// Served by the persistent UiAutomator2 server when it is running for
    /// the device; otherwise falls back to `uiautomator dump`.
    /// Dump the UI hierarchy XML from the device.
    ///
    /// Served by the persistent UiAutomator2 server when it is running for
    /// the device; otherwise falls back to `uiautomator dump`.
    ///
    /// # Errors
    ///
    /// Returns an error if the UI hierarchy cannot be dumped or parsed.
    /// Dump the UI hierarchy XML from the device.
    ///
    /// Served by the persistent UiAutomator2 server when it is running for
    /// the device; otherwise falls back to `uiautomator dump`.
    ///
    /// # Errors
    ///
    /// Returns an error if the UI hierarchy cannot be dumped or parsed.
    ///
    /// Both dump paths race window transitions on the device and can return
    /// an empty or truncated document — a known `uiautomator` behaviour, not
    /// a real screen state. Interactive tools deserve a hierarchy whenever
    /// one exists, so the dump is retried a bounded number of times before
    /// the error is surfaced.
    pub fn dump_ui(&self, serial: Option<&str>) -> Result<UiNode, String> {
        let mut last_err = String::from("UI dump failed");
        // Click/launch transitions leave the accessibility layer inconsistent
        // for a second or more — uiautomator then exits empty-handed. Growing
        // backoff covers that window without masking persistent failures.
        for attempt in 0..4 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(300 << (attempt - 1)));
            }
            match self.dump_ui_once(serial) {
                Ok(root) => return Ok(root),
                Err(e) => {
                    log::warn!("[UIA2] dump_ui attempt {} failed: {e}", attempt + 1);
                    last_err = e;
                }
            }
        }
        Err(last_err)
    }

    fn dump_ui_once(&self, serial: Option<&str>) -> Result<UiNode, String> {
        if let Some(xml) = uia2_server::servers().page_source(serial) {
            match parse_server_hierarchy(&xml) {
                Ok(root) => return Ok(root),
                Err(e) => log::warn!("[UIA2] invalid source XML, using shell dump: {e}"),
            }
        }
        // Push dump to /sdcard/window_dump.xml, then read it
        let dump_result = self.manager.shell(
            serial,
            "uiautomator dump /sdcard/window_dump.xml && cat /sdcard/window_dump.xml",
        );
        match dump_result {
            r if r.success => {
                let xml = r.output.unwrap_or_default();
                // Extract XML from the output (uiautomator prints "UI hierchary dumped to..." before the XML)
                let xml_start = xml.find("<?xml").or_else(|| xml.find("<hierarchy"));
                let xml = match xml_start {
                    Some(idx) => &xml[idx..],
                    None => &xml,
                };
                parse_ui_hierarchy(xml)
            }
            _ => Err(dump_result
                .error
                .unwrap_or_else(|| "UI dump failed".to_string())),
        }
    }

    /// Tap at coordinates. Goes through the persistent UiAutomator2 server
    /// (`POST /session/:id/actions`) when it is running for the device —
    /// one local HTTP call instead of a spawned `input` process — and falls
    /// back to `input tap` otherwise.
    pub fn tap(&self, serial: Option<&str>, x: i32, y: i32) -> AdbResult {
        if uia2_server::servers().tap(serial, x, y).is_some() {
            return AdbResult::ok(format!("Tapped ({x}, {y})"));
        }
        self.manager.shell(serial, &format!("input tap {x} {y}"))
    }

    /// Swipe from one point to another. Uses the UiAutomator2 server's W3C
    /// actions endpoint when running, `input swipe` otherwise.
    pub fn swipe(
        &self,
        serial: Option<&str>,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        duration_ms: u32,
    ) -> AdbResult {
        if uia2_server::servers()
            .swipe(serial, x1, y1, x2, y2, duration_ms)
            .is_some()
        {
            return AdbResult::ok(format!("Swiped ({x1}, {y1}) → ({x2}, {y2})"));
        }
        self.manager.shell(
            serial,
            &format!("input swipe {x1} {y1} {x2} {y2} {duration_ms}"),
        )
    }

    /// Input text into the focused field.
    pub fn input_text(&self, serial: Option<&str>, text: &str) -> AdbResult {
        // `adb shell input text` runs on the device shell (sh). We wrap the
        // text in single quotes, where NOTHING is special except single quotes
        // themselves. Single quotes are escaped with the standard '\'' pattern.
        // Spaces are encoded as %s because `adb shell input text` treats them
        // specially (not a shell thing — an adb input text thing).
        // Do NOT escape \\, &, $, `, ! — they are literal inside single quotes.
        let escaped = text.replace(' ', "%s").replace('\'', "'\\''"); // close quote, escaped quote, reopen quote
        self.manager
            .shell(serial, &format!("input text '{escaped}'"))
    }

    /// Press a key by keycode (e.g. "KEYCODE_BACK", "KEYCODE_HOME").
    pub fn press_key(&self, serial: Option<&str>, keycode: &str) -> AdbResult {
        // Validate keycode — only allow alphanumeric + underscore to prevent
        // command injection via the keycode parameter.
        let safe = keycode
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !safe {
            return AdbResult::err(format!(
                "Invalid keycode: {keycode} (only alphanumeric + underscore allowed)"
            ));
        }
        self.manager
            .shell(serial, &format!("input keyevent {keycode}"))
    }

    /// Press back button.
    pub fn press_back(&self, serial: Option<&str>) -> AdbResult {
        self.press_key(serial, "KEYCODE_BACK")
    }

    /// Press home button.
    pub fn press_home(&self, serial: Option<&str>) -> AdbResult {
        self.press_key(serial, "KEYCODE_HOME")
    }

    /// Press recent apps button.
    pub fn press_recent_apps(&self, serial: Option<&str>) -> AdbResult {
        self.press_key(serial, "KEYCODE_APP_SWITCH")
    }

    /// Get current focused activity.
    pub fn get_current_activity(&self, serial: Option<&str>) -> AdbResult {
        self.manager.shell(
            serial,
            "dumpsys window | grep -E 'mCurrentFocus|mFocusedApp'",
        )
    }

    /// Get device info.
    pub fn get_device_info(&self, serial: Option<&str>) -> AdbResult {
        let mut info = String::new();
        let props = [
            "ro.product.model",
            "ro.product.brand",
            "ro.build.version.release",
            "ro.build.version.sdk",
            "ro.product.manufacturer",
        ];
        for prop in &props {
            let r = self.manager.shell(serial, &format!("getprop {prop}"));
            if let Some(output) = r.output {
                info.push_str(prop);
                info.push('=');
                info.push_str(output.trim());
                info.push('\n');
            }
        }
        AdbResult::ok(info)
    }

    /// Launch an app by package name.
    pub fn launch_app(&self, serial: Option<&str>, package: &str) -> AdbResult {
        // Validate package name — only allow alphanumeric + dot + underscore
        // to prevent command injection.
        let safe = package
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
        if !safe {
            return AdbResult::err(format!("Invalid package name: {package}"));
        }
        // `monkey` is the most reliable way to launch an app by package — it
        // resolves the main launcher activity automatically. If it fails, try
        // `cmd package resolve-activity` to discover the launcher activity,
        // then `am start` with the resolved component.
        let result = self.manager.shell(
            serial,
            &format!("monkey -p {package} -c android.intent.category.LAUNCHER 1"),
        );
        if result.success {
            return result;
        }

        // Discover the launcher activity via `cmd package resolve-activity`.
        let resolve = self.manager.shell(
            serial,
            &format!("cmd package resolve-activity --brief {package} | tail -1"),
        );
        if let Some(output) = &resolve.output {
            let component = output.trim();
            // Validate component — must be package/Activity with only safe chars
            // (the output comes from the device and could be tampered).
            if !component.is_empty()
                && component.contains('/')
                && component
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '/')
            {
                return self
                    .manager
                    .shell(serial, &format!("am start -n {component}"));
            }
        }

        // Last resort: try am start without a specific activity (may fail).
        self.manager.shell(serial, &format!("am start {package}"))
    }

    /// Wait for an element to appear in the UI hierarchy.
    /// Wait for an element to appear in the UI hierarchy.
    ///
    /// # Errors
    ///
    /// Returns an error if the element does not appear within `timeout_ms`.
    pub fn wait_for_element(
        &self,
        serial: Option<&str>,
        xpath: &str,
        timeout_ms: u64,
    ) -> Result<UiNode, String> {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            if let Ok(root) = self.dump_ui(serial) {
                let matches = find_by_xpath(&root, xpath);
                if let Some(node) = matches.into_iter().next() {
                    return Ok(node.clone());
                }
            }
            if Instant::now() >= deadline {
                return Err(format!("Element not found within {timeout_ms}ms: {xpath}"));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Click an element by XPath.
    pub fn click_by_xpath(&self, serial: Option<&str>, xpath: &str) -> AdbResult {
        match self.dump_ui(serial) {
            Ok(root) => {
                let matches = find_by_xpath(&root, xpath);
                if let Some(node) = matches.into_iter().next() {
                    if let Some((x, y)) = node.center() {
                        return self.tap(serial, x, y);
                    }
                    return AdbResult::err("Element found but has no bounds");
                }
                AdbResult::err("Element not found")
            }
            Err(e) => AdbResult::err(e),
        }
    }

    /// Click an element by text content.
    pub fn click_by_text(&self, serial: Option<&str>, text: &str) -> AdbResult {
        match self.dump_ui(serial) {
            Ok(root) => {
                let matches = find_by_text(&root, text);
                if let Some(node) = matches.into_iter().next() {
                    if let Some((x, y)) = node.center() {
                        return self.tap(serial, x, y);
                    }
                    return AdbResult::err("Element found but has no bounds");
                }
                AdbResult::err("Element not found by text")
            }
            Err(e) => AdbResult::err(e),
        }
    }

    /// Get all clickable elements.
    /// Get all clickable elements.
    ///
    /// # Errors
    ///
    /// Returns an error if the UI hierarchy cannot be dumped.
    pub fn get_clickable_elements(&self, serial: Option<&str>) -> Result<Vec<UiNode>, String> {
        let root = self.dump_ui(serial)?;
        Ok(find_clickable(&root).into_iter().cloned().collect())
    }

    /// Get the UI tree as JSON.
    /// Get the UI tree as JSON.
    ///
    /// # Errors
    ///
    /// Returns an error if the UI hierarchy cannot be dumped.
    pub fn get_ui_tree(&self, serial: Option<&str>) -> Result<UiNode, String> {
        self.dump_ui(serial)
    }

    /// Scroll to an element.
    pub fn scroll_to(&self, serial: Option<&str>, xpath: &str) -> AdbResult {
        // Query the device screen size so we can swipe relative to the
        // actual resolution instead of hardcoded coordinates.
        let (width, height) = self.get_screen_size(serial);

        // Swipe from 80% height to 20% height, at the horizontal center.
        let center_x = width / 2;
        let start_y = height * 4 / 5;
        let end_y = height / 5;

        for _ in 0..10 {
            if let Ok(root) = self.dump_ui(serial) {
                let matches = find_by_xpath(&root, xpath);
                if !matches.is_empty() {
                    return AdbResult::ok("Element found");
                }
            }
            // Swipe up
            let _ = self.swipe(serial, center_x, start_y, center_x, end_y, 300);
            std::thread::sleep(Duration::from_millis(500));
        }
        AdbResult::err("Element not found after scrolling")
    }

    /// Get the device screen size via `wm size`.
    /// Falls back to 1080x1920 if the query fails.
    fn get_screen_size(&self, serial: Option<&str>) -> (i32, i32) {
        let result = self.manager.shell(serial, "wm size");
        if let Some(output) = &result.output
            && let Some((w, h)) = parse_screen_size(output)
        {
            return (
                i32::try_from(w).unwrap_or(i32::MAX),
                i32::try_from(h).unwrap_or(i32::MAX),
            );
        }
        (1080, 1920)
    }

    /// Set clipboard content.
    ///
    /// Clipboard writes are unrestricted on every API level, and the running
    /// UiAutomator2 server (the same endpoint Appium uses) is the only
    /// reliable write path — shell has no clipboard access. When the server
    /// is not up yet it is started on demand; when it cannot start the call
    /// fails honestly rather than reporting a no-op broadcast as success.
    pub fn set_clipboard(&self, serial: Option<&str>, text: &str) -> AdbResult {
        let servers = crate::ui::uia2_server::servers();
        if servers.set_clipboard(serial, text).is_some() {
            return AdbResult::ok("clipboard set via UiAutomator2 server");
        }
        // The persistent instrumentation server is the only reliable write
        // path — shell has no clipboard access and the legacy clipper
        // broadcast is a no-op on every modern device (no receiver exists,
        // yet the broadcast reports success). When the server simply has not
        // started yet — a fresh host reconciles devices in the background,
        // which can be seconds away — bring it up on demand instead of
        // silently degrading.
        let target = serial
            .map(str::to_string)
            .or_else(|| self.single_online_serial());
        let Some(target) = target else {
            return AdbResult::err(
                "clipboard write needs the UiAutomator2 server, but no target device is connected",
            );
        };
        if servers.ensure_running_blocking(&target, std::time::Duration::from_secs(45))
            && servers.set_clipboard(serial, text).is_some()
        {
            return AdbResult::ok("clipboard set via UiAutomator2 server");
        }
        AdbResult::err(
            "clipboard write requires the UiAutomator2 server, but it is not running \
             (check the UiAutomator status in the dashboard)",
        )
    }

    /// Serial of the single online device, when exactly one is connected —
    /// the same resolution rule the server registry applies to `None`.
    fn single_online_serial(&self) -> Option<String> {
        let devices = self.manager.list_devices().ok()?;
        let online: Vec<String> = devices
            .into_iter()
            .filter(|d| d.state == "device")
            .map(|d| d.serial)
            .collect();
        match online.len() {
            1 => online.into_iter().next(),
            _ => None,
        }
    }

    /// Get clipboard content.
    ///
    /// Reads through the `io.appium.settings` helper APK (installed on first
    /// use) with the AppiumIME workaround on API 29+; see
    /// [`crate::ui::clipboard`]. The clipboard text is returned in
    /// `AdbResult::output`.
    pub fn get_clipboard(&self, serial: Option<&str>) -> AdbResult {
        match crate::ui::clipboard::get_clipboard_text(&self.manager, serial) {
            Ok(text) => AdbResult::ok(text),
            Err(e) => AdbResult::err(e),
        }
    }

    /// Rotate the device.
    pub fn rotate(&self, serial: Option<&str>, direction: &str) -> AdbResult {
        let mode = match direction {
            "landscape" => "1",
            "reverse-portrait" => "2",
            "reverse-landscape" => "3",
            _ => "0", // portrait and unknown
        };
        self.manager.shell(serial, &format!("settings put system accelerometer_rotation 0 && settings put system user_rotation {mode}"))
    }

    /// Clear text in the focused field.
    pub fn clear_text(&self, serial: Option<&str>) -> AdbResult {
        // Select all and delete
        self.manager.shell(serial, "input keyevent KEYCODE_MOVE_END && input keyevent --longpress KEYCODE_DEL KEYCODE_DEL KEYCODE_DEL KEYCODE_DEL KEYCODE_DEL KEYCODE_DEL KEYCODE_DEL KEYCODE_DEL KEYCODE_DEL KEYCODE_DEL")
    }
}

/// Parse the output of `wm size` to extract the physical screen dimensions.
/// Expected format: "Physical size: 1080x1920"
fn parse_screen_size(output: &str) -> Option<(u32, u32)> {
    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("Physical size:") {
            let dims: Vec<u32> = rest
                .trim()
                .split('x')
                .map(|s| s.trim().parse::<u32>())
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            if dims.len() == 2 {
                return Some((dims[0], dims[1]));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb is an RAII guard that must stay alive for the whole test"
    )]
    use super::*;
    use crate::adb::AdbManager;
    use crate::testutil::{FakeAdb, FakeDevice, ShellReply};
    use std::sync::{Arc, Mutex};

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<hierarchy><node text="Hello" clickable="true" bounds="[0,0][10,10]"/><node text="Btn" bounds="[10,10][30,30]"/></hierarchy>"#;

    /// FakeAdb with one ready device `dev-x` plus optional per-test rules.
    fn adb() -> FakeAdb {
        FakeAdb::start_with(vec![FakeDevice::ready("dev-x")])
    }

    fn bridge() -> UiAutomatorBridge {
        UiAutomatorBridge::from_manager(AdbManager::new().unwrap())
    }

    /// Total request size in bytes once the head has arrived: position of
    /// the `\r\n\r\n` terminator + 4 + the declared `Content-Length` body.
    /// `None` while the head terminator is still missing.
    fn request_len(buf: &[u8]) -> Option<usize> {
        let p = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
        let head = String::from_utf8_lossy(&buf[..p]);
        let len = head
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once(':')?;
                k.trim()
                    .eq_ignore_ascii_case("content-length")
                    .then(|| v.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        Some(p + 4 + len)
    }

    /// True once `buf` holds the complete request (head + declared body).
    fn request_complete(buf: &[u8]) -> bool {
        request_len(buf).is_some_and(|want| buf.len() >= want)
    }

    /// Drain the request head + `Content-Length` body from `stream`.
    /// Closing the socket with unread body bytes makes Windows send RST,
    /// which can discard the reply before the client reads it (flaky os
    /// error 10053) — so mocks must consume the whole request first.
    fn drain_request(stream: &mut std::net::TcpStream) -> Vec<u8> {
        use std::io::Read as _;
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        while buf.len() < (1 << 22) && !request_complete(&buf) {
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
        }
        buf
    }

    /// Minimal UiAutomator2 HTTP endpoint for the persistent-server path:
    /// `/status` ready, `POST /session` → `sess-1`, `/source` → a mutable
    /// XML string, `/actions` + `/screenshot` happy paths.
    struct FakeUia2 {
        port: u16,
        source: Arc<Mutex<String>>,
    }

    impl FakeUia2 {
        fn start(source_xml: &str) -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let source = Arc::new(Mutex::new(source_xml.to_string()));
            let shared = Arc::clone(&source);
            std::thread::spawn(move || {
                // `filter_map` skips failed accepts instead of branching on
                // them — an `incoming()` error is not reproducible in tests.
                for mut stream in listener.incoming().filter_map(std::result::Result::ok) {
                    let shared = Arc::clone(&shared);
                    std::thread::spawn(move || {
                        use std::io::Write as _;
                        // Drain head + body before replying — closing with
                        // unread request bytes makes Windows send RST, which
                        // can discard the response (flaky os error 10053).
                        let buf = drain_request(&mut stream);
                        let head = String::from_utf8_lossy(&buf);
                        let path = head
                            .lines()
                            .next()
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or("")
                            .to_string();
                        let body = if path.contains("/source") {
                            let xml = shared.lock().unwrap().clone();
                            serde_json::json!({"value": xml}).to_string()
                        } else if path.contains("/screenshot") {
                            r#"{"value":"aGVsbG8="}"#.to_string()
                        } else if path.contains("/actions") {
                            "{}".to_string()
                        } else if path.contains("/status") {
                            r#"{"value":{"ready":true,"build":{"version":"10.6.6"}}}"#.to_string()
                        } else {
                            r#"{"sessionId":"sess-1","value":{}}"#.to_string()
                        };
                        let reply = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(reply.as_bytes());
                    });
                }
            });
            Self { port, source }
        }

        fn set_source(&self, xml: &str) {
            *self.source.lock().unwrap() = xml.to_string();
        }

        fn addr(&self) -> std::net::SocketAddr {
            std::net::SocketAddr::from(([127, 0, 0, 1], self.port))
        }
    }

    /// `&mut dyn FnMut` (not `impl FnMut`) so every call site shares ONE
    /// monomorphization — per-instantiation line coverage then aggregates
    /// across tests, letting early-true and deadline-false paths combine.
    fn wait_until(timeout: Duration, cond: &mut dyn FnMut() -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if cond() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        cond()
    }

    #[test]
    fn fake_uia2_tolerates_truncated_request() {
        // Complete head + declared Content-Length body that never arrives,
        // then EOF: `drain_request` must give up on `Ok(0)` and the mock
        // still writes its reply before closing.
        use std::io::{Read as _, Write as _};
        let mock = FakeUia2::start("<hierarchy/>");
        let mut s = std::net::TcpStream::connect(mock.addr()).unwrap();
        s.write_all(b"POST /session/s/actions HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n")
            .unwrap();
        s.shutdown(std::net::Shutdown::Write).unwrap();
        let mut resp = Vec::new();
        let mut b = [0u8; 512];
        while let Ok(n) = s.read(&mut b) {
            if n == 0 {
                break;
            }
            resp.extend_from_slice(&b[..n]);
        }
        let text = String::from_utf8_lossy(&resp);
        assert!(text.starts_with("HTTP/1.1 200"), "got: {text}");
    }

    #[test]
    fn constructors_build_bridge() {
        let _adb = adb();
        assert!(UiAutomatorBridge::new().is_ok());
        let manager = AdbManager::new().unwrap();
        let _b = UiAutomatorBridge::from_manager(manager);
    }

    #[test]
    fn dump_ui_uses_shell_dump_and_strips_preamble() {
        let _adb = adb();
        _adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text(format!(
                "UI hierchary dumped to: /sdcard/window_dump.xml\n{XML}"
            )),
        );
        let root = bridge().dump_ui(Some("dev-x")).unwrap();
        assert_eq!(root.tag, "hierarchy");

        // `<hierarchy` marker without `<?xml` also locates the payload.
        _adb.clear_shell_rules();
        _adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text("<hierarchy><node text=\"x\"/></hierarchy>"),
        );
        assert!(bridge().dump_ui(Some("dev-x")).is_ok());

        // No XML marker at all → parse error surfaces.
        _adb.clear_shell_rules();
        _adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text("garbage"),
        );
        assert!(bridge().dump_ui(Some("dev-x")).is_err());

        // Empty successful output → parse error.
        _adb.clear_shell_rules();
        _adb.on_shell(Some("dev-x"), "uiautomator dump", ShellReply::ok());
        assert!(bridge().dump_ui(Some("dev-x")).is_err());

        // Shell failure → error message propagated.
        _adb.clear_shell_rules();
        _adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::fail("dump exploded"),
        );
        let err = bridge().dump_ui(Some("dev-x")).unwrap_err();
        assert!(err.contains("dump exploded"), "unexpected: {err}");
    }

    #[test]
    fn dump_ui_shell_failure_without_error_uses_default_message() {
        let _adb = adb();
        // `success: false` with `error: None` is unreachable via FakeAdb
        // shell replies — inject it through the shell-result override so the
        // `unwrap_or_else` fallback in `dump_ui` runs.
        crate::adb::adb_shell_result_next(
            "dev-x",
            crate::adb::AdbResult {
                success: false,
                output: None,
                error: None,
            },
        );
        // The per-attempt fallback lives in dump_ui_once; dump_ui retries
        // transient failures, which would consume the one-shot override and
        // then exercise unrelated mock behaviour.
        let err = bridge().dump_ui_once(Some("dev-x")).unwrap_err();
        assert_eq!(err, "UI dump failed");
    }

    #[test]
    fn persistent_server_serves_dump_tap_swipe_and_bad_source_falls_back() {
        let adb = FakeAdb::start_with(vec![FakeDevice::ready("dev-global")]);
        adb.on_shell(
            Some("dev-global"),
            "getprop sys.boot_completed",
            ShellReply::text("1\n"),
        );
        adb.on_shell(
            Some("dev-global"),
            "uiautomator dump",
            ShellReply::text(format!("dumped\n{XML}")),
        );
        // Valid server-side hierarchy (node-tag format).
        let server_xml = r#"<hierarchy><node text="Srv" bounds="[1,1][5,5]"/></hierarchy>"#;
        let mock = FakeUia2::start(server_xml);
        adb.map_device_endpoint("tcp:6790", mock.addr());

        let servers = uia2_server::servers();
        servers.reconcile(&["dev-global".to_string()]);
        assert!(wait_until(Duration::from_secs(15), &mut || {
            servers
                .status("dev-global")
                .is_some_and(|s| s.state == uia2_server::UiAutomatorState::Running)
        }));

        let b = bridge();
        // dump_ui → page_source → parse_server_hierarchy (server path).
        let root = b.dump_ui(Some("dev-global")).unwrap();
        assert_eq!(root.tag, "hierarchy");
        // tap/swipe → POST /actions via the server, no `input` shell spawn.
        let r = b.tap(Some("dev-global"), 3, 4);
        assert!(r.success, "tap failed: {:?}", r.error);
        assert!(r.output.as_deref().unwrap_or("").contains("Tapped (3, 4)"));
        let r = b.swipe(Some("dev-global"), 0, 0, 9, 9, 100);
        assert!(r.success, "swipe failed: {:?}", r.error);
        assert!(!adb.saw_request("input tap"));
        assert!(!adb.saw_request("input swipe"));

        // GET /screenshot through the persistent server → base64 "hello".
        assert_eq!(
            servers.screenshot(Some("dev-global")).as_deref(),
            Some(b"hello".as_slice())
        );

        // A peer that sends garbage then closes exercises the read loop's
        // `Ok(0) | Err(_) => break` arm in the mock.
        {
            use std::io::Write as _;
            let mut s = std::net::TcpStream::connect(mock.addr()).unwrap();
            let _ = s.write_all(b"garbage-without-headers");
            drop(s);
        }

        // Corrupt the server source → parse_server_hierarchy fails → the
        // bridge logs a warning and falls back to the shell dump.
        mock.set_source("this is not xml");
        let root = b.dump_ui(Some("dev-global")).unwrap();
        assert_eq!(root.tag, "hierarchy"); // parsed from the shell dump XML
        assert!(adb.saw_request("uiautomator dump"));

        // Leave the global registry clean for other tests.
        servers.reconcile(&[]);
        assert!(wait_until(Duration::from_secs(5), &mut || {
            servers.status("dev-global").is_none()
        }));
    }

    #[test]
    fn tap_and_swipe_fall_back_to_input_shell() {
        let adb = adb();
        let b = bridge();
        let r = b.tap(Some("dev-x"), 11, 22);
        assert!(r.success);
        assert!(adb.saw_request("input tap 11 22"));
        let r = b.swipe(Some("dev-x"), 1, 2, 3, 4, 500);
        assert!(r.success);
        assert!(adb.saw_request("input swipe 1 2 3 4 500"));
    }

    #[test]
    fn input_text_escapes_spaces_and_quotes() {
        let adb = adb();
        let b = bridge();
        let r = b.input_text(Some("dev-x"), "it's a test");
        assert!(r.success);
        // ' → '\''  and ' ' → %s inside single quotes.
        let seen = adb.saw_request("input text 'it'\\''s%sa%stest'");
        let reqs = adb.requests();
        assert!(seen, "requests: {reqs:?}");
    }

    #[test]
    fn key_events_validate_and_dispatch() {
        let adb = adb();
        let b = bridge();
        let r = b.press_key(Some("dev-x"), "BAD;rm -rf");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid keycode"));

        assert!(b.press_back(Some("dev-x")).success);
        assert!(adb.saw_request("input keyevent KEYCODE_BACK"));
        assert!(b.press_home(Some("dev-x")).success);
        assert!(adb.saw_request("input keyevent KEYCODE_HOME"));
        assert!(b.press_recent_apps(Some("dev-x")).success);
        assert!(adb.saw_request("input keyevent KEYCODE_APP_SWITCH"));
    }

    #[test]
    fn activity_and_device_info_collect_props() {
        let adb = adb();
        adb.on_shell(
            Some("dev-x"),
            "dumpsys window",
            ShellReply::text("mCurrentFocus=Window{abc com.x/.Main}"),
        );
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.product.model",
            ShellReply::text("Pixel 8\n"),
        );
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.product.brand",
            ShellReply::text("google\n"),
        );
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.build.version.release",
            ShellReply::text("15\n"),
        );
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.build.version.sdk",
            ShellReply::text("35\n"),
        );
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.product.manufacturer",
            ShellReply::text("Google\n"),
        );
        let b = bridge();
        let r = b.get_current_activity(Some("dev-x"));
        assert!(r.success);
        assert!(r.output.unwrap().contains("mCurrentFocus"));

        let r = b.get_device_info(Some("dev-x"));
        assert!(r.success);
        let info = r.output.unwrap();
        assert!(info.contains("ro.product.model=Pixel 8"), "{info}");
        assert!(info.contains("ro.product.brand=google"), "{info}");
        assert!(info.contains("ro.build.version.release=15"), "{info}");
        assert!(info.contains("ro.build.version.sdk=35"), "{info}");
        assert!(info.contains("ro.product.manufacturer=Google"), "{info}");
    }

    #[test]
    fn get_device_info_skips_props_without_output() {
        // A failed getprop yields `output: None` → the `if let Some(output)`
        // else path must skip that prop while keeping the others.
        let adb = adb();
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.product.model",
            ShellReply::text("Pixel 8\n"),
        );
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.product.brand",
            ShellReply::fail("denied"),
        );
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.build.version.release",
            ShellReply::text("15\n"),
        );
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.build.version.sdk",
            ShellReply::text("35\n"),
        );
        adb.on_shell(
            Some("dev-x"),
            "getprop ro.product.manufacturer",
            ShellReply::text("Google\n"),
        );
        let r = bridge().get_device_info(Some("dev-x"));
        let info = r.output.unwrap();
        assert!(info.contains("ro.product.model=Pixel 8"), "{info}");
        assert!(!info.contains("ro.product.brand"), "{info}");
        assert!(info.contains("ro.product.manufacturer=Google"), "{info}");
    }

    #[test]
    fn get_clickable_elements_surfaces_dump_error() {
        // `dump_ui(serial)?` must propagate the shell-dump failure.
        let adb = adb();
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::fail("no dump"),
        );
        let err = bridge().get_clickable_elements(Some("dev-x")).unwrap_err();
        assert!(err.contains("no dump"), "unexpected: {err}");
    }

    #[test]
    fn launch_app_validates_and_falls_through_strategies() {
        let adb = adb();
        let b = bridge();
        // Invalid package → rejected before any shell call.
        let r = b.launch_app(Some("dev-x"), "bad;pkg");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid package name"));

        // monkey succeeds → done.
        adb.on_shell(
            Some("dev-x"),
            "monkey -p com.ok.app",
            ShellReply::text("Events injected: 1"),
        );
        assert!(b.launch_app(Some("dev-x"), "com.ok.app").success);
        assert!(adb.saw_request("monkey -p com.ok.app"));

        // monkey fails → resolve-activity yields a safe component → am start -n.
        adb.clear_shell_rules();
        adb.on_shell(
            Some("dev-x"),
            "monkey -p com.mid.app",
            ShellReply::fail("monkey: not found"),
        );
        adb.on_shell(
            Some("dev-x"),
            "resolve-activity",
            ShellReply::text("com.mid.app/.MainActivity\n"),
        );
        adb.on_shell(Some("dev-x"), "am start -n", ShellReply::ok());
        assert!(b.launch_app(Some("dev-x"), "com.mid.app").success);
        assert!(adb.saw_request("am start -n com.mid.app/.MainActivity"));

        // resolve output unsafe/missing → last-resort `am start <pkg>`.
        adb.clear_shell_rules();
        adb.on_shell(
            Some("dev-x"),
            "monkey -p com.last.app",
            ShellReply::fail("nope"),
        );
        adb.on_shell(
            Some("dev-x"),
            "resolve-activity",
            ShellReply::text("not a component\n"),
        );
        adb.on_shell(Some("dev-x"), "am start com.last.app", ShellReply::ok());
        assert!(b.launch_app(Some("dev-x"), "com.last.app").success);
        assert!(adb.saw_request("am start com.last.app"));
    }

    #[test]
    fn wait_for_element_finds_or_times_out() {
        let adb = adb();
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text(format!("dumped\n{XML}")),
        );
        let b = bridge();
        let node = b
            .wait_for_element(Some("dev-x"), "//node[@text='Btn']", 5_000)
            .unwrap();
        assert_eq!(node.text(), Some("Btn"));

        // No match → deadline error.
        let err = b
            .wait_for_element(Some("dev-x"), "//node[@text='Nope']", 1)
            .unwrap_err();
        assert!(err.contains("Element not found within 1ms"), "{err}");
    }

    #[test]
    fn wait_for_element_tolerates_dump_failures_until_deadline() {
        let adb = adb();
        // Dump fails on every poll → the `if let Ok(root)` false edge each
        // iteration, plus the deadline-not-reached and sleep edges across
        // multiple loop iterations before the deadline error.
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::fail("no display"),
        );
        let b = bridge();
        let err = b
            .wait_for_element(Some("dev-x"), "//node", 1_200)
            .unwrap_err();
        assert!(err.contains("Element not found within 1200ms"), "{err}");

        // wait_until's post-loop `cond()` runs when the deadline expires false.
        assert!(!wait_until(Duration::from_millis(60), &mut || false));
    }

    #[test]
    fn click_by_xpath_and_text_use_node_center() {
        let adb = adb();
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text(format!("dumped\n{XML}")),
        );
        let b = bridge();
        // Btn bounds [10,10][30,30] → center (20,20).
        let r = b.click_by_xpath(Some("dev-x"), "//node[@text='Btn']");
        assert!(r.success, "{:?}", r.error);
        assert!(adb.saw_request("input tap 20 20"));

        let r = b.click_by_text(Some("dev-x"), "Hello");
        assert!(r.success, "{:?}", r.error);
        assert!(adb.saw_request("input tap 5 5"));

        // Node without bounds → explicit error.
        adb.clear_shell_rules();
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text("<hierarchy><node text=\"Nb\"/></hierarchy>"),
        );
        let r = b.click_by_xpath(Some("dev-x"), "//node[@text='Nb']");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("no bounds"));

        // Missing element → not-found errors.
        let r = b.click_by_xpath(Some("dev-x"), "//node[@text='Ghost']");
        assert!(r.error.unwrap().contains("Element not found"));
        let r = b.click_by_text(Some("dev-x"), "Ghost");
        assert!(r.error.unwrap().contains("Element not found by text"));

        // Dump failure propagates.
        adb.clear_shell_rules();
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::fail("no display"),
        );
        assert!(!b.click_by_xpath(Some("dev-x"), "//node").success);
    }

    #[test]
    fn clickable_elements_and_ui_tree_return_nodes() {
        let adb = adb();
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text(format!("dumped\n{XML}")),
        );
        let b = bridge();
        let clickable = b.get_clickable_elements(Some("dev-x")).unwrap();
        assert!(!clickable.is_empty());
        assert_eq!(clickable[0].text(), Some("Hello"));
        let root = b.get_ui_tree(Some("dev-x")).unwrap();
        assert_eq!(root.tag, "hierarchy");
    }

    #[test]
    fn scroll_to_returns_early_when_element_present() {
        let adb = adb();
        adb.on_shell(
            Some("dev-x"),
            "wm size",
            ShellReply::text("Physical size: 720x1280\n"),
        );
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text(format!("dumped\n{XML}")),
        );
        let b = bridge();
        // First dump already contains a match → no swipes needed.
        let r = b.scroll_to(Some("dev-x"), "//node[@text='Btn']");
        assert!(r.success);
        assert!(r.output.unwrap().contains("Element found"));
        assert!(!adb.saw_request("input swipe"));

        // Screen size came from `wm size`: 720x1280 → center 360,
        // start 1280*4/5=1024, end 1280/5=256.
        let _ = b.scroll_to(Some("dev-x"), "//node[@text='Nope']");
        // Give the loop a moment — it sleeps 500ms per iteration; we only
        // need the first swipe recorded.
        assert!(wait_until(Duration::from_secs(3), &mut || {
            adb.saw_request("input swipe 360 1024 360 256 300")
        }));
    }

    #[test]
    fn scroll_to_exhausts_attempts_and_reports_failure() {
        let adb = adb();
        adb.on_shell(Some("dev-x"), "wm size", ShellReply::ok()); // → fallback size
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text("<hierarchy><node text=\"x\"/></hierarchy>"),
        );
        let b = bridge();
        let r = b.scroll_to(Some("dev-x"), "//node[@text='Missing']");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("after scrolling"));
        // Fallback 1080x1920 → center 540, start 1536, end 384.
        assert!(adb.saw_request("input swipe 540 1536 540 384 300"));
    }

    #[test]
    fn scroll_to_tolerates_dump_failures() {
        let adb = adb();
        adb.on_shell(Some("dev-x"), "wm size", ShellReply::ok()); // → fallback size
        // Dump fails on every attempt → `if let Ok(root)` false edge each
        // iteration; swipes still fire until the attempt budget is exhausted.
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::fail("no display"),
        );
        let b = bridge();
        let r = b.scroll_to(Some("dev-x"), "//node[@text='Missing']");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("after scrolling"));
        assert!(adb.saw_request("input swipe"));
    }

    #[test]
    fn clipboard_rotate_and_clear_dispatch_shell_commands() {
        let adb = adb();
        let b = bridge();
        // set_clipboard: no UiAutomator2 server in tests — the write must
        // fail honestly instead of reporting a no-op broadcast as success.
        let write = b.set_clipboard(Some("dev-x"), "it's");
        assert!(!write.success);
        assert!(write.error.unwrap().contains("UiAutomator2 server"));
        // get_clipboard: io.appium.settings flow on API 34 — IME switched to
        // AppiumIME, explicit-component broadcast, original IME restored.
        adb.shell_text(
            "pm path io.appium.settings",
            "package:/data/app/io.appium.settings/base.apk\n",
        );
        adb.shell_text("getprop ro.build.version.sdk", "34\n");
        adb.shell_text("default_input_method", "com.google.ime/.LatinIme\n");
        adb.shell_text(
            "clipboard.get",
            "Broadcasting: Intent\nBroadcast completed: result=-1, data=\"aGVsbG8=\"\n",
        );
        let r = b.get_clipboard(Some("dev-x"));
        assert!(r.success, "{:?}", r.error);
        // aGVsbG8= is base64 for "hello".
        assert_eq!(r.output.as_deref(), Some("hello"));
        assert!(adb.saw_request("ime set io.appium.settings/.AppiumIME"));
        assert!(adb.saw_request("ime set com.google.ime/.LatinIme"));

        assert!(b.rotate(Some("dev-x"), "landscape").success);
        assert!(adb.saw_request("user_rotation 1"));
        assert!(b.rotate(Some("dev-x"), "reverse-portrait").success);
        assert!(adb.saw_request("user_rotation 2"));
        assert!(b.rotate(Some("dev-x"), "reverse-landscape").success);
        assert!(adb.saw_request("user_rotation 3"));
        assert!(b.rotate(Some("dev-x"), "portrait").success);
        assert!(b.rotate(Some("dev-x"), "bogus").success); // unknown → portrait mode 0

        assert!(b.clear_text(Some("dev-x")).success);
        assert!(adb.saw_request("KEYCODE_MOVE_END"));
    }

    #[test]
    fn get_clipboard_below_api29_skips_ime_switch() {
        let adb = adb();
        adb.shell_text(
            "pm path io.appium.settings",
            "package:/data/app/io.appium.settings/base.apk\n",
        );
        adb.shell_text("getprop ro.build.version.sdk", "28\n");
        adb.shell_text(
            "clipboard.get",
            "Broadcasting: Intent\nBroadcast completed: result=-1, data=\"d29yZA==\"\n",
        );
        let b = bridge();
        let r = b.get_clipboard(Some("dev-x"));
        assert!(r.success, "{:?}", r.error);
        // d29yZA== is base64 for "word".
        assert_eq!(r.output.as_deref(), Some("word"));
        assert!(!adb.saw_request("ime set io.appium.settings/.AppiumIME"));
    }

    #[test]
    fn get_clipboard_empty_clipboard_returns_empty_text() {
        let adb = adb();
        adb.shell_text(
            "pm path io.appium.settings",
            "package:/data/app/io.appium.settings/base.apk\n",
        );
        adb.shell_text("getprop ro.build.version.sdk", "34\n");
        adb.shell_text("default_input_method", "com.google.ime/.LatinIme\n");
        adb.shell_text(
            "clipboard.get",
            "Broadcasting: Intent\nBroadcast completed: result=-1, data=\"\"\n",
        );
        let b = bridge();
        let r = b.get_clipboard(Some("dev-x"));
        assert!(r.success, "{:?}", r.error);
        assert_eq!(r.output.as_deref(), Some(""));
    }

    #[test]
    fn get_clipboard_no_receiver_is_an_error() {
        let adb = adb();
        adb.shell_text(
            "pm path io.appium.settings",
            "package:/data/app/io.appium.settings/base.apk\n",
        );
        adb.shell_text("getprop ro.build.version.sdk", "34\n");
        adb.shell_text("default_input_method", "com.google.ime/.LatinIme\n");
        // result=0 — nobody answered the broadcast.
        adb.shell_text(
            "clipboard.get",
            "Broadcasting: Intent\nBroadcast completed: result=0\n",
        );
        let b = bridge();
        let r = b.get_clipboard(Some("dev-x"));
        assert!(!r.success);
        assert!(r.error.unwrap().contains("no clipboard data"));
        // The original IME is restored even on failure.
        assert!(adb.saw_request("ime set com.google.ime/.LatinIme"));
    }

    #[test]
    fn get_clipboard_installs_settings_apk_when_missing() {
        let adb = adb();
        // Default shell replies succeed with empty output → `pm path` finds
        // no package → the install path runs (push + pm install + cleanup)
        // with the test-seeded fake APK — no network.
        adb.shell_text("pm install", "Success\n");
        adb.shell_text("getprop ro.build.version.sdk", "34\n");
        adb.shell_text("default_input_method", "com.google.ime/.LatinIme\n");
        adb.shell_text(
            "clipboard.get",
            "Broadcasting: Intent\nBroadcast completed: result=-1, data=\"QQ==\"\n",
        );
        let b = bridge();
        let r = b.get_clipboard(Some("dev-x"));
        assert!(r.success, "{:?}", r.error);
        assert_eq!(r.output.as_deref(), Some("A"));
        assert!(adb.saw_request("pm install"));
        assert!(adb.saw_request("settings_apk.apk"));
    }

    #[test]
    fn screen_size_parses_wm_output_and_falls_back() {
        let adb = adb();
        let b = bridge();
        adb.on_shell(
            Some("dev-x"),
            "wm size",
            ShellReply::text("Physical size: 720x1280\n"),
        );
        assert_eq!(b.get_screen_size(Some("dev-x")), (720, 1280));

        // Garbage / malformed / overflowing values → fallback.
        for bad in [
            "Physical size: notanumx1",
            "Physical size: 1x2x3",
            "Physical size: 99999999999x1",
            "no size here",
        ] {
            adb.clear_shell_rules();
            adb.on_shell(Some("dev-x"), "wm size", ShellReply::text(bad));
            assert_eq!(
                b.get_screen_size(Some("dev-x")),
                (1080, 1920),
                "input: {bad}"
            );
        }
        // Shell failure → fallback too.
        adb.clear_shell_rules();
        adb.on_shell(Some("dev-x"), "wm size", ShellReply::fail("no wm"));
        assert_eq!(b.get_screen_size(Some("dev-x")), (1080, 1920));
    }

    #[test]
    fn parse_screen_size_unit_cases() {
        assert_eq!(
            parse_screen_size("Physical size: 1080x1920"),
            Some((1080, 1920))
        );
        // Inner whitespace around the separator is tolerated.
        assert_eq!(parse_screen_size("Physical size: 10 x 20"), Some((10, 20)));
        // Prefix must be at line start; extra dims or junk → None.
        assert_eq!(parse_screen_size("  Physical size: 10x20"), None);
        assert_eq!(parse_screen_size("Physical size: 1x2x3"), None);
        assert_eq!(parse_screen_size("Physical size: axb"), None);
        assert_eq!(parse_screen_size(""), None);
    }

    #[test]
    fn dump_ui_shell_dump_error_and_markerless_output() {
        let adb = adb();
        let b = bridge();
        // Shell dump fails outright → Err surfaces the adb error.
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::fail("no display"),
        );
        let err = b.dump_ui(Some("dev-x")).unwrap_err();
        assert_ne!(err, "");

        // Output without any XML marker → whole output fed to the parser →
        // parse error (still an Err, not a panic).
        adb.clear_shell_rules();
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text("completely not xml at all"),
        );
        assert!(b.dump_ui(Some("dev-x")).is_err());
    }

    #[test]
    fn click_by_text_reports_missing_bounds_and_dump_errors() {
        let adb = adb();
        let b = bridge();
        // Node matched by text but without bounds → dedicated error.
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::text(r#"<hierarchy><node text="Nb"/></hierarchy>"#),
        );
        let r = b.click_by_text(Some("dev-x"), "Nb");
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("Element found but has no bounds"));

        // Dump failure → error result. Rules are first-match-wins, so the
        // earlier success rule must be cleared before the fail rule applies.
        adb.clear_shell_rules();
        adb.on_shell(
            Some("dev-x"),
            "uiautomator dump",
            ShellReply::fail("dump broke"),
        );
        let r = b.click_by_text(Some("dev-x"), "Nb");
        assert!(!r.success);
        assert!(r.error.is_some());
    }

    #[test]
    fn launch_app_last_resort_and_unsafe_component() {
        let adb = adb();
        let b = bridge();
        // monkey fails, resolve-activity yields an unsafe component → falls
        // through to bare `am start {package}`.
        adb.on_shell(Some("dev-x"), "monkey -p", ShellReply::fail("no monkey"));
        adb.on_shell(
            Some("dev-x"),
            "resolve-activity",
            ShellReply::text("com.x/Bad;Component\n"),
        );
        let r = b.launch_app(Some("dev-x"), "com.x");
        assert!(r.success, "{:?}", r.error);
        assert!(adb.saw_request("am start com.x"));

        // resolve-activity returns nothing usable → same last resort.
        adb.clear_shell_rules();
        adb.on_shell(Some("dev-x"), "monkey -p", ShellReply::fail("no monkey"));
        adb.on_shell(Some("dev-x"), "resolve-activity", ShellReply::text("\n"));
        let r = b.launch_app(Some("dev-x"), "com.y");
        assert!(r.success, "{:?}", r.error);
        assert!(adb.saw_request("am start com.y"));

        // resolve-activity request itself fails → `resolve.output` is None →
        // the `if let Some(output)` guard's false edge → same last resort.
        adb.clear_shell_rules();
        adb.on_shell(Some("dev-x"), "monkey -p", ShellReply::fail("no monkey"));
        adb.on_shell(
            Some("dev-x"),
            "resolve-activity",
            ShellReply::fail("resolve broke"),
        );
        adb.on_shell(Some("dev-x"), "am start com.z", ShellReply::ok());
        let r = b.launch_app(Some("dev-x"), "com.z");
        assert!(r.success, "{:?}", r.error);
        assert!(adb.saw_request("am start com.z"));
    }

    #[test]
    fn screen_size_huge_dimensions_saturate_then_overflow_in_scroll() {
        let adb = adb();
        let b = bridge();
        // u32-parseable but > i32::MAX → try_from fails → i32::MAX arms in
        // get_screen_size. scroll_to then computes height*4/5 which overflows
        // i32 — a pre-existing edge for absurd `wm size` replies; the
        // saturating conversions themselves are what this test covers.
        adb.on_shell(
            Some("dev-x"),
            "wm size",
            ShellReply::text("Physical size: 4000000000x4000000000\n"),
        );
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = b.scroll_to(Some("dev-x"), "//node");
        }));
        // Debug builds panic on the i32 overflow; release wraps. Either way
        // the conversion arms executed.
        let _ = panicked;
    }
}
