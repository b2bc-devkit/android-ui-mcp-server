//! `diag_logs` — read the MCP server's own internal diagnostic log stream.
//!
//! This is the same line stream the admin UI renders in the Diagnostics
//! panel: every `log` crate record captured by the `CompositeLogger` plus
//! wizard/terminal status lines pushed through `Diagnostics::log`. Unlike
//! `adb_logcat`/`adb_app_logs` (which read logs *from the device*), this
//! tool exposes the server's own runtime — pairing/discovery activity,
//! adb-server health, scrcpy/uia2 lifecycle, tool dispatch tracing.

use crate::diagnostics::Diagnostics;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

/// Maximum lines a single call may return — identical to the ring buffer
/// capacity in `diagnostics.rs`, so it never truncates below what the
/// server even retains.
const MAX_COUNT: usize = 1000;
/// Default number of recent lines returned when `count` is not provided.
const DEFAULT_COUNT: usize = 100;

pub(super) struct LogsTool;

impl LogsTool {
    pub(super) fn new() -> Self {
        Self
    }
}

/// Severity rank of a log level name — mirrors the ordering the Diagnostics
/// panel uses (trace < debug < info < warn < error). `WARNING`/`FATAL` are
/// accepted aliases because terminal-echo lines carry those names.
fn severity(level: &str) -> Option<u64> {
    match level.to_ascii_uppercase().as_str() {
        "TRACE" => Some(0),
        "DEBUG" => Some(1),
        "INFO" => Some(2),
        "WARN" | "WARNING" => Some(3),
        "ERROR" | "FATAL" => Some(4),
        _ => None,
    }
}

/// Parse a captured line into `(level, message)`. The canonical format is
/// `[<rfc3339>] [<LEVEL>] <message>` (see `CompositeLogger`); lines pushed
/// raw through `Diagnostics::log` (wizard status, terminal echoes) do not
/// match and fall back to `INFO` with the whole line as the message —
/// exactly what the UI's `parseLogs` does for unparsable lines.
fn parse_line(line: &str) -> (&str, &str) {
    // `[iso] [LEVEL] message` — the level bracket must be uppercase letters
    // only, matching the UI's LOG_LINE_RE.
    let rest = line.strip_prefix('[');
    let Some(rest) = rest else {
        return ("INFO", line);
    };
    let Some((iso, after_iso)) = rest.split_once(']') else {
        return ("INFO", line);
    };
    if iso.is_empty() {
        return ("INFO", line);
    }
    let after_iso = after_iso.trim_start();
    let Some(level_rest) = after_iso.strip_prefix('[') else {
        return ("INFO", line);
    };
    let Some((level, after_level)) = level_rest.split_once(']') else {
        return ("INFO", line);
    };
    if level.is_empty() || !level.bytes().all(|b| b.is_ascii_uppercase()) {
        return ("INFO", line);
    }
    (level, after_level.trim_start())
}

/// Extract the canonical component tag from the message part of a line —
/// a direct port of the UI's `extractLogComponent`: scan the leading
/// `[TAG]` groups, skip bracketed junk (timestamps, level names), take the
/// first valid tag, drop its `::fn` suffix and lowercase it. Untagged lines
/// report `other`.
fn extract_component(message: &str) -> String {
    // Validate one tag candidate: `[A-Za-z_][A-Za-z0-9_:.-]*` — the UI's
    // COMPONENT_TAG_RE, which rejects ISO timestamps and bracketed prose.
    fn valid_tag(tag: &str) -> bool {
        let mut chars = tag.chars();
        match chars.next() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
            _ => return false,
        }
        chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-'))
    }

    let mut rest = message;
    while let Some(after_open) = rest.strip_prefix('[') {
        let Some((tag, after_close)) = after_open.split_once(']') else {
            break;
        };
        let tag = tag.trim();
        if valid_tag(tag) && severity(tag).is_none() {
            return tag.split("::").next().unwrap_or(tag).to_lowercase();
        }
        rest = after_close.trim_start();
    }
    "other".to_string()
}

/// One filter pass over the buffer: lines at or above `min_level` whose
/// canonical component equals `component` (when set) and which contain
/// `search` case-insensitively (when set). Pure — the test suite exercises
/// it without any global state.
fn filter_lines(
    lines: &[String],
    min_level: Option<u64>,
    component: Option<&str>,
    search: Option<&str>,
) -> Vec<String> {
    let search_lower = search.map(str::to_lowercase);
    lines
        .iter()
        .filter(|line| {
            if let Some(min) = min_level {
                let (level, _) = parse_line(line);
                let line_severity = severity(level).unwrap_or(2);
                if line_severity < min {
                    return false;
                }
            }
            if let Some(wanted) = component {
                let (_, message) = parse_line(line);
                if extract_component(message) != wanted {
                    return false;
                }
            }
            if let Some(needle) = &search_lower
                && !line.to_lowercase().contains(needle.as_str())
            {
                return false;
            }
            true
        })
        .cloned()
        .collect()
}

#[async_trait::async_trait]
impl McpTool for LogsTool {
    fn name(&self) -> &str {
        "diag_logs"
    }

    fn description(&self) -> &str {
        "Read the MCP server's own internal diagnostic logs — the same stream shown in the Diagnostics panel of the admin UI (pairing/discovery, adb-server health, scrcpy/uia2 lifecycle, tool dispatch). Use this to troubleshoot the server itself; use adb_logcat or adb_app_logs for logs from the Android device."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "count": { "type": "number", "description": "Number of most recent matching lines to return (default 100, max 1000 — the buffer never retains more)" },
                "level": { "type": "string", "enum": ["trace", "debug", "info", "warn", "error"], "description": "Minimum severity: 'error' returns errors only, 'warn' returns warnings and errors, and so on down to 'trace' which returns everything" },
                "component": { "type": "string", "description": "Canonical component tag to filter by (e.g. 'adb', 'daemon', 'scrcpy', 'uia2', 'emulator', 'net', 'diagnostics'). Component tags are the bracketed prefixes on log messages; the response's `components` field lists the tags currently present in the buffer. Use 'other' for untagged lines" },
                "search": { "type": "string", "description": "Case-insensitive substring filter applied to the raw line (e.g. a device serial, an endpoint, 'track-devices')" }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[diag_logs] called with args: {args:?}");

        let count = args
            .get("count")
            .and_then(serde_json::Value::as_u64)
            .map_or(DEFAULT_COUNT, |n| usize::try_from(n).unwrap_or(MAX_COUNT))
            .clamp(1, MAX_COUNT);

        let min_level = match args.get("level").and_then(serde_json::Value::as_str) {
            None => None,
            Some(level) => {
                if let Some(rank) = severity(level) {
                    Some(rank)
                } else {
                    log::error!("[diag_logs] invalid level: {level}");
                    return ToolResult::err(format!(
                        "Invalid level: {level} — expected one of trace, debug, info, warn, error"
                    ));
                }
            }
        };

        let component = args
            .get("component")
            .and_then(serde_json::Value::as_str)
            .map(str::to_lowercase);
        let search = args.get("search").and_then(serde_json::Value::as_str);

        let Some(diagnostics) = Diagnostics::try_global() else {
            log::error!("[diag_logs] diagnostics not initialized");
            return ToolResult::err(
                "Internal diagnostics are not initialized — the MCP server host is still starting up",
            );
        };

        let buffer = diagnostics.recent_logs().await;
        let buffer_lines = buffer.len();
        let matched = filter_lines(&buffer, min_level, component.as_deref(), search);
        let matched_total = matched.len();
        let lines: Vec<String> = matched
            .into_iter()
            .skip(matched_total.saturating_sub(count))
            .collect();

        // Distinct component tags present in the whole buffer — discovery
        // aid so the agent learns what it can filter `component` by without
        // a second exploratory call. BTreeSet iteration is already sorted.
        let components: Vec<String> = {
            let mut set = std::collections::BTreeSet::new();
            for line in &buffer {
                let (_, message) = parse_line(line);
                set.insert(extract_component(message));
            }
            set.into_iter().collect()
        };

        let mut data = serde_json::Map::new();
        data.insert("lines".into(), json!(lines));
        data.insert("count".into(), json!(lines.len()));
        data.insert("matched".into(), json!(matched_total));
        data.insert("bufferLines".into(), json!(buffer_lines));
        data.insert("components".into(), json!(components));

        log::trace!(
            "[diag_logs] returning {} of {matched_total} matching lines (buffer: {buffer_lines})",
            lines.len()
        );
        ToolResult::ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(level: &str, message: &str) -> String {
        format!("[2026-12-17T10:00:00.000Z] [{level}] {message}")
    }

    #[test]
    fn parse_line_reads_canonical_format() {
        let canonical = line("DEBUG", "[ADB] hello");
        let (level, message) = parse_line(&canonical);
        assert_eq!(level, "DEBUG");
        assert_eq!(message, "[ADB] hello");
    }

    #[test]
    fn parse_line_falls_back_for_raw_lines() {
        assert_eq!(
            parse_line("bare wizard status"),
            ("INFO", "bare wizard status")
        );
        // Missing level bracket.
        assert_eq!(
            parse_line("[2026-12-17T10:00:00.000Z] no level here"),
            ("INFO", "[2026-12-17T10:00:00.000Z] no level here")
        );
        // Lowercase level is rejected (the UI regex only accepts [A-Z]+).
        let lowercase = line("debug", "msg");
        assert_eq!(parse_line(&lowercase), ("INFO", lowercase.as_str()));
        // Empty iso / empty level / unterminated brackets.
        assert_eq!(parse_line("[] [INFO] x"), ("INFO", "[] [INFO] x"));
        assert_eq!(parse_line("[ts] [] x"), ("INFO", "[ts] [] x"));
        assert_eq!(parse_line("[unterminated"), ("INFO", "[unterminated"));
        assert_eq!(
            parse_line("[ts] [unterminated"),
            ("INFO", "[ts] [unterminated")
        );
        assert_eq!(parse_line(""), ("INFO", ""));
    }

    #[test]
    fn extract_component_matches_ui_semantics() {
        assert_eq!(extract_component("[ADB] track-devices error"), "adb");
        assert_eq!(
            extract_component("[scrcpy_manager::start] x"),
            "scrcpy_manager"
        );
        assert_eq!(extract_component("no tag here"), "other");
        // Level-looking tags are skipped, not mistaken for components.
        assert_eq!(extract_component("[ERROR] [NET] real tag"), "net");
        assert_eq!(extract_component("[DEBUG] only level"), "other");
        // Bracketed junk that is not a valid tag is skipped.
        assert_eq!(
            extract_component("[2026-12-17T10:00:00Z] [DAEMON] x"),
            "daemon"
        );
        // Casing folds to lowercase.
        assert_eq!(extract_component("[App] x"), "app");
        // Empty-bracket groups are skipped.
        assert_eq!(extract_component("[] [UIA2] x"), "uia2");
        // Unterminated first bracket → no scan at all.
        assert_eq!(extract_component("[unterminated x"), "other");
        // Tags with characters outside the valid set are rejected partway.
        assert_eq!(extract_component("[foo bar] x"), "other");
    }

    #[test]
    fn severity_ranks_all_level_names() {
        assert_eq!(severity("trace"), Some(0));
        assert_eq!(severity("DEBUG"), Some(1));
        assert_eq!(severity("Info"), Some(2));
        assert_eq!(severity("warn"), Some(3));
        assert_eq!(severity("WARNING"), Some(3));
        assert_eq!(severity("error"), Some(4));
        assert_eq!(severity("FATAL"), Some(4));
        assert_eq!(severity("verbose"), None);
    }

    #[test]
    fn filter_lines_applies_level_component_search() {
        let lines = vec![
            line("TRACE", "[ADB] trace noise"),
            line("DEBUG", "[NET] mdns scan"),
            line("INFO", "[ADB] device online emulator-5554"),
            line("WARN", "[SCRCPY] encoder slow"),
            line("ERROR", "[ADB] track-devices failed"),
            "wizard status line without format".to_string(),
        ];

        // Minimum level warn → WARN + ERROR only.
        let filtered = filter_lines(&lines, Some(3), None, None);
        assert_eq!(filtered.len(), 2);
        assert!(filtered[0].contains("encoder slow"));

        // Component filter canonicalizes the same way the UI does.
        let filtered = filter_lines(&lines, None, Some("adb"), None);
        assert_eq!(filtered.len(), 3);

        // Search is case-insensitive over the raw line.
        let filtered = filter_lines(&lines, None, None, Some("EMULATOR-5554"));
        assert_eq!(filtered.len(), 1);

        // Combined: component + level.
        let filtered = filter_lines(&lines, Some(4), Some("adb"), None);
        assert_eq!(filtered.len(), 1);
        assert!(filtered[0].contains("track-devices failed"));

        // Unformatted lines count as INFO → excluded at warn, included at info.
        let filtered = filter_lines(&lines, Some(2), None, None);
        assert!(filtered.iter().any(|l| l.starts_with("wizard status")));
        let filtered = filter_lines(&lines, Some(3), None, None);
        assert!(!filtered.iter().any(|l| l.starts_with("wizard status")));
    }

    #[tokio::test]
    async fn execute_reads_the_global_diagnostics_buffer() {
        let diag = Diagnostics::init_logger("diag-logs-tool-test");
        let marker = format!("diag-test-marker-{}", std::process::id());
        let mut seeded: Vec<String> = (0..5)
            .map(|i| line("INFO", &format!("[DIAGTEST] seeded line {i}")))
            .collect();
        seeded.push(line("ERROR", &format!("[DIAGTEST] {marker}")));
        diag.set_logs(seeded).await;

        let tool = LogsTool::new();
        // Metadata methods are wired through the registry's definition().
        assert_eq!(tool.name(), "diag_logs");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["type"], json!("object"));

        let result = tool
            .execute(&json!({"component": "diagtest", "level": "error", "search": marker}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["count"], json!(1));
        assert_eq!(result.data["matched"], json!(1));
        assert!(
            result.data["lines"][0]
                .as_str()
                .unwrap()
                .contains("[DIAGTEST]")
        );
        assert!(result.data["bufferLines"].as_u64().unwrap() >= 6);
        assert!(
            result.data["components"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c == "diagtest")
        );

        // count truncates to the most recent matching lines — of the six
        // diagtest lines (seeded 0..=4 + marker) the last two are
        // "seeded line 4" and the marker line.
        let result = tool
            .execute(&json!({"component": "diagtest", "count": 2}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["count"], json!(2));
        assert!(
            result.data["lines"][0]
                .as_str()
                .unwrap()
                .contains("seeded line 4")
        );
        assert!(result.data["lines"][1].as_str().unwrap().contains(&marker));

        diag.clear_logs().await;
    }

    #[tokio::test]
    async fn execute_rejects_invalid_level() {
        let _diag = Diagnostics::init_logger("diag-logs-tool-test");
        let tool = LogsTool::new();
        let result = tool.execute(&json!({"level": "verbose"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid level"));
    }

    #[tokio::test]
    async fn execute_errors_without_global_diagnostics() {
        Diagnostics::set_force_no_global(true);
        let tool = LogsTool::new();
        let result = tool.execute(&json!({})).await;
        Diagnostics::set_force_no_global(false);
        assert!(!result.success);
        assert!(result.error.unwrap().contains("not initialized"));
    }
}
