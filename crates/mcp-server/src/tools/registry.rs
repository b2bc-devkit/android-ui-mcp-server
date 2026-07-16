//! Tool trait and registry — the core abstraction for all 82 MCP tools.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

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
        match self.tools.get(name) {
            Some(tool) => Ok(tool.execute(args).await),
            None => Err(anyhow::anyhow!("Unknown tool: {name}")),
        }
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
