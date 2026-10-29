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
    pub fn dump_ui(&self, serial: Option<&str>) -> Result<UiNode, String> {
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
    pub fn set_clipboard(&self, serial: Option<&str>, text: &str) -> AdbResult {
        // Escape single quotes for the shell wrapper to prevent command injection.
        // Using single quotes around the value prevents $ ` " \ expansion.
        let escaped = text.replace('\'', "'\\''");
        self.manager.shell(
            serial,
            &format!("am broadcast -a clipper.set -e text '{escaped}'"),
        )
    }

    /// Get clipboard content.
    pub fn get_clipboard(&self, serial: Option<&str>) -> AdbResult {
        self.manager.shell(serial, "am broadcast -a clipper.get")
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
