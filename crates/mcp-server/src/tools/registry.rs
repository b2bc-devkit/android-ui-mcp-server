//! Tool trait and registry — the core abstraction for all 82 MCP tools.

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
    /// Create a new tool registry with all 82 MCP tools registered.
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

    /// Register all 82 MCP tools from the adb, ui, and pw submodules.
    fn register_all(&mut self) {
        // ADB tools (22)
        crate::tools::adb::register_all(self);
        // UI tools (32)
        crate::tools::ui::register_all(self);
        // Playwright/WebView tools (28)
        crate::tools::pw::register_all(self);
    }
}
