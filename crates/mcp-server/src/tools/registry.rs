//! Tool trait and registry — the core abstraction for all 83 MCP tools.

use ahash::RandomState;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Tools that modify device state and should be serialized per-device to
/// prevent concurrent conflicts (e.g. two AI agents clicking simultaneously
/// on the same emulator). Read-only tools (screenshot, getTree, devices) are
/// excluded — they don't conflict with each other.
static STATE_MUTATING_TOOLS: phf::Set<&'static str> = phf::phf_set! {
    // UI interaction tools — modify on-screen state
    "ui_click",
    "ui_click_by_text",
    "ui_clear_text",
    "ui_input_text",
    "ui_press_key",
    "ui_swipe",
    "ui_scroll_to",
    "ui_back",
    "ui_home",
    "ui_recent_apps",
    "ui_launch_app",
    "ui_dismiss_dialog",
    "ui_grant_permission",
    "ui_rotate",
    "ui_play_actions",
    "ui_set_clipboard",
    "ui_record_actions",
    "ui_highlight_element",
    "ui_webview",
    // ADB tools — modify device system state
    "adb_install",
    "adb_uninstall",
    "adb_clear_app_data",
    "adb_start_activity",
    "adb_broadcast_intent",
    "adb_set_permission",
    "adb_wifi_connect",
    "adb_wifi_disconnect",
    "adb_forward_port",
    "adb_reverse_port",
    "adb_push",
    "adb_shell",
    "adb_run_as_shell",
    "adb_hot_reload",
    // Playwright/WebView tools — modify page state
    "pw_click",
    "pw_fill",
    "pw_press",
    "pw_scroll",
    "pw_scroll_into_view",
    "pw_scroll_to",
    "pw_set_value",
    "pw_react_set_input",
    "pw_react_click",
    "pw_inject_script",
    "pw_eval",
    "pw_poll_eval",
    "pw_select_react_component",
    "pw_clear_console_log",
};

/// Static definition of a tool: name, description, and JSON Schema for arguments.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolDefinition {
    /// MCP tool name (e.g. "ui_click").
    pub name: String,
    /// Human-readable tool description shown to the AI client.
    pub description: String,
    /// JSON Schema for the tool's arguments.
    pub input_schema: Value,
}

/// Result of a tool execution — serialized as JSON and returned to the MCP client.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ToolResult {
    /// Whether the tool execution succeeded.
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Error message present only when `success` is false.
    pub error: Option<String>,
    /// Free-form payload fields flattened into the result JSON.
    #[serde(flatten)]
    pub data: serde_json::Map<String, Value>,
    /// Pre-serialized JSON fragments merged into the object after `data`.
    /// Lets tools hand a large payload (e.g. the UI tree) to the wire
    /// without materializing a `serde_json::Value` DOM first — the value is
    /// serialized exactly once, into `RawValue`'s buffer.
    #[serde(skip)]
    pub raw: Vec<(String, Box<serde_json::value::RawValue>)>,
}

impl Serialize for ToolResult {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = s.serialize_map(Some(
            1 + usize::from(self.error.is_some()) + self.data.len() + self.raw.len(),
        ))?;
        map.serialize_entry("success", &self.success)?;
        if let Some(error) = &self.error {
            map.serialize_entry("error", error)?;
        }
        for (key, value) in &self.data {
            map.serialize_entry(key, value)?;
        }
        for (key, value) in &self.raw {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

impl ToolResult {
    /// Create a successful tool result with the given data map.
    pub fn ok(data: serde_json::Map<String, Value>) -> Self {
        Self {
            success: true,
            error: None,
            data,
            raw: Vec::new(),
        }
    }

    /// Create a failed tool result with the given error message.
    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            error: Some(msg.into()),
            data: serde_json::Map::new(),
            raw: Vec::new(),
        }
    }

    /// Attach `value` under `key` as pre-serialized JSON — serialized once
    /// into a `RawValue` buffer instead of the `Value` DOM that
    /// `data.insert(key, serde_json::to_value(v))` would build and re-walk
    /// on serialization.
    ///
    /// # Errors
    ///
    /// Returns an error if `value` cannot be serialized to JSON.
    pub fn insert_raw(
        &mut self,
        key: impl Into<String>,
        value: &impl Serialize,
    ) -> Result<(), String> {
        let raw =
            serde_json::value::to_raw_value(value).map_err(|e| format!("serialize result: {e}"))?;
        self.raw.push((key.into(), raw));
        Ok(())
    }
}

impl std::fmt::Display for ToolResult {
    /// Renders the error message when present, otherwise a short success
    /// summary. This lets `ToolResult` be used directly in `log::error!("...",
    /// e)` and similar `format!` sites where the `Err` variant of a
    /// `Result<_, ToolResult>` is logged before being returned.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.error {
            Some(msg) => f.write_str(msg),
            None => {
                if self.success {
                    f.write_str("ok")
                } else {
                    f.write_str("error (no message)")
                }
            }
        }
    }
}

/// Common trait for all MCP tool implementations.
/// Each tool is a struct implementing this trait, following the same pattern
/// as the TypeScript `McpTool` interface.
#[async_trait::async_trait]
pub trait McpTool: Send + Sync {
    /// Tool name as exposed to MCP clients (e.g. `adb_devices`).
    fn name(&self) -> &str;

    /// Human-readable description shown in the MCP tool list.
    fn description(&self) -> &str;

    /// JSON Schema describing accepted arguments.
    fn input_schema(&self) -> Value;

    /// Execute the tool with the given arguments.
    async fn execute(&self, args: &Value) -> ToolResult;

    /// Convenience: return the ToolDefinition.
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: self.name().to_string(),
            description: self.description().to_string(),
            input_schema: self.input_schema(),
        }
    }
}

/// A registered tool together with its definition, built once at registration
/// (tool schemas are static).
struct RegisteredTool {
    /// The underlying tool implementation.
    tool: Arc<dyn McpTool>,
    /// The static tool definition (name, description, input_schema).
    definition: Arc<ToolDefinition>,
}

impl std::fmt::Debug for RegisteredTool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegisteredTool")
            .field("definition", &self.definition)
            .finish_non_exhaustive()
    }
}

/// Central registry of all MCP tools.
#[derive(Debug)]
pub struct ToolRegistry {
    /// Registered tools keyed by tool name.
    tools: HashMap<String, RegisteredTool, RandomState>,
    /// Definitions snapshot, sorted by tool name.
    definitions: Vec<Arc<ToolDefinition>>,
    /// Per-device mutexes for state-mutating tools. When two AI agents call
    /// `ui_click` on the same serial concurrently, the second call waits for
    /// the first to complete. Read-only tools bypass this lock.
    device_locks: parking_lot::Mutex<HashMap<String, Arc<Mutex<()>>, RandomState>>,
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolRegistry {
    /// Create a new tool registry with all 83 MCP tools registered.
    pub fn new() -> Self {
        let mut registry = Self {
            tools: HashMap::default(),
            definitions: Vec::new(),
            device_locks: parking_lot::Mutex::new(HashMap::default()),
        };
        registry.register_all();
        registry
    }

    /// Return the number of registered tools.
    pub fn tool_count(&self) -> usize {
        self.tools.len()
    }

    /// All tool definitions, sorted by name.
    pub fn list_definitions(&self) -> Vec<Arc<ToolDefinition>> {
        self.definitions.clone()
    }

    /// Look up a tool definition by name.
    pub fn definition(&self, name: &str) -> Option<Arc<ToolDefinition>> {
        self.tools.get(name).map(|t| Arc::clone(&t.definition))
    }

    /// Execute a registered tool by name with the given JSON arguments.
    ///
    /// # Errors
    ///
    /// Returns an error if no tool with the given name is registered.
    pub async fn execute_tool(&self, name: &str, args: &Value) -> Result<ToolResult> {
        let tool = &self
            .tools
            .get(name)
            .ok_or_else(|| anyhow::anyhow!("Unknown tool: {name}"))?
            .tool;

        // For state-mutating tools, acquire a per-device lock to serialize
        // concurrent calls from multiple AI agents on the same device.
        if STATE_MUTATING_TOOLS.contains(name)
            && let Some(serial) = args.get("serial").and_then(|s| s.as_str())
        {
            let lock = self.get_device_lock(serial);
            let _guard = lock.lock().await;
            return Ok(tool.execute(args).await);
        }

        Ok(tool.execute(args).await)
    }

    /// Get or create a per-device mutex for serializing state-mutating tool calls.
    fn get_device_lock(&self, serial: &str) -> Arc<Mutex<()>> {
        let mut locks = self.device_locks.lock();
        if let Some(lock) = locks.get(serial) {
            return Arc::clone(lock);
        }
        log::debug!("[registry] creating new device lock for serial '{serial}'");
        let lock = Arc::new(Mutex::new(()));
        locks.insert(serial.to_string(), Arc::clone(&lock));
        lock
    }

    /// Register a tool in the registry.
    pub fn register(&mut self, tool: Arc<dyn McpTool>) {
        let definition = Arc::new(tool.definition());
        let name = definition.name.clone();
        match self
            .definitions
            .binary_search_by(|d| d.name.as_str().cmp(&name))
        {
            Ok(index) => self.definitions[index] = Arc::clone(&definition),
            Err(index) => self.definitions.insert(index, Arc::clone(&definition)),
        }
        if self
            .tools
            .insert(name.clone(), RegisteredTool { tool, definition })
            .is_some()
        {
            log::warn!("Duplicate tool registration: {name}");
        }
    }

    /// Register all 83 MCP tools from the adb, ui, pw and diag submodules.
    fn register_all(&mut self) {
        // ADB tools (22)
        crate::tools::adb::register_all(self);
        // UI tools (32)
        crate::tools::ui::register_all(self);
        // Playwright/WebView tools (28)
        crate::tools::pw::register_all(self);
        // Diagnostics tools (1)
        crate::tools::diag::register_all(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Registry with no tools — avoids registering all 83 real tools in
    /// unit tests that only exercise registry mechanics.
    fn empty_registry() -> ToolRegistry {
        ToolRegistry {
            tools: HashMap::default(),
            definitions: Vec::new(),
            device_locks: parking_lot::Mutex::new(HashMap::default()),
        }
    }

    /// Fake tool returning a canned result; `marker` lands in `data` so
    /// tests can tell which registration won a duplicate replace.
    struct FakeTool {
        name: &'static str,
        marker: &'static str,
        calls: std::sync::atomic::AtomicUsize,
    }

    #[async_trait::async_trait]
    impl McpTool for FakeTool {
        fn name(&self) -> &str {
            self.name
        }

        fn description(&self) -> &str {
            "fake tool for registry tests"
        }

        fn input_schema(&self) -> Value {
            json!({"type": "object", "properties": {}})
        }

        async fn execute(&self, _args: &Value) -> ToolResult {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut data = serde_json::Map::new();
            data.insert("marker".to_string(), json!(self.marker));
            ToolResult::ok(data)
        }
    }

    fn fake_tool(name: &'static str, marker: &'static str) -> Arc<dyn McpTool> {
        Arc::new(FakeTool {
            name,
            marker,
            calls: std::sync::atomic::AtomicUsize::new(0),
        })
    }

    /// Serializer that always fails — exercises `insert_raw`'s error arm.
    struct BadSerialize;

    impl Serialize for BadSerialize {
        fn serialize<S: serde::Serializer>(&self, _s: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("cannot serialize"))
        }
    }

    #[test]
    fn tool_result_ok_serializes_data_and_raw() {
        let mut data = serde_json::Map::new();
        data.insert("count".to_string(), json!(3));
        let mut result = ToolResult::ok(data);
        result
            .insert_raw("blob", &json!({"nested": [1, 2, 3]}))
            .expect("raw insert");

        let value = serde_json::to_value(&result).expect("serialize result");
        assert_eq!(value["success"], json!(true));
        // `data` is flattened → `count` sits at the top level.
        assert_eq!(value["count"], json!(3));
        // `raw` entries are merged after `data`.
        assert_eq!(value["blob"]["nested"][1], json!(2));
        // No `error` key when None.
        assert!(value.get("error").is_none());

        // Deserialize round-trip covers the derived impl.
        let back: ToolResult = serde_json::from_value(value).expect("deserialize");
        assert!(back.success);
        assert_eq!(back.data["count"], json!(3));
    }

    #[test]
    fn tool_result_err_serializes_error_field() {
        let result = ToolResult::err("boom");
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("boom"));

        let value = serde_json::to_value(&result).expect("serialize");
        assert_eq!(value["success"], json!(false));
        assert_eq!(value["error"], json!("boom"));
    }

    #[test]
    fn tool_result_display_covers_all_arms() {
        assert_eq!(ToolResult::err("bad news").to_string(), "bad news");
        assert_eq!(ToolResult::ok(serde_json::Map::new()).to_string(), "ok");
        // success=false with no error message → fallback text.
        let bare = ToolResult {
            success: false,
            error: None,
            data: serde_json::Map::new(),
            raw: Vec::new(),
        };
        assert_eq!(bare.to_string(), "error (no message)");
    }

    #[test]
    fn tool_result_insert_raw_propagates_serialize_error() {
        let mut result = ToolResult::ok(serde_json::Map::new());
        let err = result.insert_raw("k", &BadSerialize).unwrap_err();
        assert!(err.contains("serialize result"));
        assert!(result.raw.is_empty());
    }

    #[test]
    fn registry_register_keeps_definitions_sorted() {
        let mut registry = empty_registry();
        registry.register(fake_tool("zz_last", "m1"));
        registry.register(fake_tool("aa_first", "m2"));
        registry.register(fake_tool("mm_mid", "m3"));

        let defs = registry.list_definitions();
        let names: Vec<&str> = defs.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["aa_first", "mm_mid", "zz_last"]);
        // `definition()` is built once at registration from the trait default.
        let def = registry.definition("mm_mid").expect("definition");
        assert_eq!(def.description, "fake tool for registry tests");
        assert!(def.input_schema.is_object());
        // Definition serialization covers the derive.
        let json = serde_json::to_string(&*def).expect("serialize def");
        assert!(json.contains("mm_mid"));
        let round: ToolDefinition = serde_json::from_str(&json).expect("deserialize def");
        assert_eq!(round.name, "mm_mid");
    }

    #[test]
    fn registry_duplicate_registration_replaces_tool() {
        let mut registry = empty_registry();
        registry.register(fake_tool("dup_tool", "first"));
        registry.register(fake_tool("dup_tool", "second"));

        // Still one entry — the second registration replaced the first.
        assert_eq!(registry.tool_count(), 1);
        assert_eq!(registry.list_definitions().len(), 1);
    }

    #[tokio::test]
    async fn execute_tool_unknown_name_errors() {
        let registry = empty_registry();
        let err = registry
            .execute_tool("no_such_tool", &json!({}))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("Unknown tool: no_such_tool"));
    }

    #[tokio::test]
    async fn execute_tool_dispatches_and_marks_results() {
        let mut registry = empty_registry();
        registry.register(fake_tool("plain_read", "read-ok"));

        // Read-only path (name not in STATE_MUTATING_TOOLS) → direct execute.
        let result = registry
            .execute_tool("plain_read", &json!({"serial": "dev-1"}))
            .await
            .unwrap();
        assert!(result.success);
        assert_eq!(result.data["marker"], json!("read-ok"));

        // Mutating tool + string serial → per-device lock path. Second call
        // with the same serial exercises `get_device_lock`'s cache hit.
        registry.register(fake_tool("ui_click", "click-ok"));
        for _ in 0..2 {
            let result = registry
                .execute_tool("ui_click", &json!({"serial": "dev-1", "x": 1}))
                .await
                .unwrap();
            assert_eq!(result.data["marker"], json!("click-ok"));
        }
        // Same tool, different serial → second device lock entry.
        let result = registry
            .execute_tool("ui_click", &json!({"serial": "dev-2"}))
            .await
            .unwrap();
        assert!(result.success);
        // Mutating tool but serial missing / non-string → direct path.
        let result = registry
            .execute_tool("ui_click", &json!({"x": 1}))
            .await
            .unwrap();
        assert!(result.success);
        let result = registry
            .execute_tool("ui_click", &json!({"serial": 42}))
            .await
            .unwrap();
        assert!(result.success);
    }

    #[test]
    fn full_registry_registers_all_tools_sorted() {
        let registry = ToolRegistry::new();
        // Exact count anchors the number documented across the READMEs,
        // rustdoc and the e2e wire-level assertions.
        assert_eq!(registry.tool_count(), 83);
        let defs = registry.list_definitions();
        assert_eq!(defs.len(), registry.tool_count());
        // Definitions are sorted by name.
        let names: Vec<&str> = defs.iter().map(|d| d.name.as_str()).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted);
        // Spot-check a known tool definition + lookup miss.
        assert!(registry.definition("ui_click").is_some());
        assert!(registry.definition("diag_logs").is_some());
        assert!(registry.definition("definitely_not_a_tool").is_none());
        // Debug impls for registry + registered tools.
        let dbg = format!("{registry:?}");
        assert!(dbg.contains("ToolRegistry"));
    }

    #[test]
    fn default_constructs_full_registry() {
        let registry = ToolRegistry::default();
        assert!(registry.tool_count() > 0);
        assert!(!registry.list_definitions().is_empty());
    }

    #[tokio::test]
    async fn execute_tool_runs_real_registered_tool() {
        // Smoke: a real tool from the full registry executes (or fails
        // gracefully) without panicking — covers the production dispatch.
        let registry = ToolRegistry::new();
        let result = registry.execute_tool("adb_devices", &json!({})).await;
        // Whatever the outcome, the call must return (no hang/panic).
        let _ = result;
    }
}
