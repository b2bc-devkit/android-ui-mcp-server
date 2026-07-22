//! Tool trait and registry — the core abstraction for all 82 MCP tools.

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
const STATE_MUTATING_TOOLS: &[&str] = &[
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
];

/// Static definition of a tool: name, description, and JSON Schema for arguments.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// Result of a tool execution — serialized as JSON and returned to the MCP client.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(flatten)]
    pub data: serde_json::Map<String, Value>,
}

impl ToolResult {
    pub fn ok(data: serde_json::Map<String, Value>) -> Self {
        Self {
            success: true,
            error: None,
            data,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            error: Some(msg.into()),
            data: serde_json::Map::new(),
        }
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

/// Central registry of all MCP tools.
pub struct ToolRegistry {
    tools: HashMap<String, Arc<dyn McpTool>>,
    /// Per-device mutexes for state-mutating tools. When two AI agents call
    /// `ui_click` on the same serial concurrently, the second call waits for
    /// the first to complete. Read-only tools bypass this lock.
    device_locks: Arc<std::sync::Mutex<HashMap<String, Arc<Mutex<()>>>>>,
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            tools: HashMap::new(),
            device_locks: Arc::new(std::sync::Mutex::new(HashMap::new())),
        };
        registry.register_all();
        registry
    }

    pub fn tool_count(&self) -> usize {
        self.tools.len()
    }

    pub fn list_definitions(&self) -> Vec<ToolDefinition> {
        self.tools.values().map(|t| t.definition()).collect()
    }

    pub fn definition(&self, name: &str) -> Option<ToolDefinition> {
        self.tools.get(name).map(|t| t.definition())
    }

    pub async fn execute_tool(&self, name: &str, args: &Value) -> Result<ToolResult> {
        let tool = self
            .tools
            .get(name)
            .ok_or_else(|| anyhow::anyhow!("Unknown tool: {name}"))?;

        // For state-mutating tools, acquire a per-device lock to serialize
        // concurrent calls from multiple AI agents on the same device.
        if STATE_MUTATING_TOOLS.contains(&name) {
            if let Some(serial) = args.get("serial").and_then(|s| s.as_str()) {
                let lock = self.get_device_lock(serial);
                let _guard = lock.lock().await;
                return Ok(tool.execute(args).await);
            }
        }

        Ok(tool.execute(args).await)
    }

    /// Get or create a per-device mutex.
    fn get_device_lock(&self, serial: &str) -> Arc<Mutex<()>> {
        let mut locks = self.device_locks.lock().unwrap_or_else(|e| {
            log::error!("[registry] device_locks mutex poisoned: {e}");
            e.into_inner()
        });
        locks
            .entry(serial.to_string())
            .or_insert_with(|| {
                log::debug!("[registry] creating new device lock for serial '{serial}'");
                Arc::new(Mutex::new(()))
            })
            .clone()
    }

    pub fn register(&mut self, tool: Arc<dyn McpTool>) {
        let name = tool.name().to_string();
        if self.tools.insert(name.clone(), tool).is_some() {
            log::warn!("Duplicate tool registration: {name}");
        }
    }

    fn register_all(&mut self) {
        // ADB tools (22)
        crate::tools::adb::register_all(self);
        // UI tools (32)
        crate::tools::ui::register_all(self);
        // Playwright/WebView tools (28)
        crate::tools::pw::register_all(self);
    }
}
