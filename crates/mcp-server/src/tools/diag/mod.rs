//! Diagnostics tools — 1 tool for introspecting the MCP server itself.
//!
//! Distinct from the `adb_*` log tools (`adb_logcat`, `adb_app_logs`), which
//! read logs *from the Android device*: the `diag_*` category exposes the
//! server's own runtime — the same internal stream the admin UI renders in
//! the Diagnostics panel.

use crate::tools::registry::ToolRegistry;
use std::sync::Arc;

mod logs;

/// Register all diagnostics tools into the registry.
pub fn register_all(registry: &mut ToolRegistry) {
    registry.register(Arc::new(logs::LogsTool::new()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `register_all` wires the diagnostics tool into a registry.
    /// Registration also builds the tool's `definition()` — which calls
    /// `name()`, `description()` and `input_schema()` — so this exercises
    /// the metadata methods as well.
    #[test]
    fn register_all_registers_the_diag_tool() {
        let mut registry = ToolRegistry::new();
        register_all(&mut registry);
        let definition = registry.definition("diag_logs");
        assert!(
            definition.is_some(),
            "missing tool definition for diag_logs"
        );
        let definition = definition.unwrap();
        assert_eq!(definition.name, "diag_logs");
        assert_ne!(definition.description, "");
        assert_eq!(definition.input_schema["type"], serde_json::json!("object"));
    }
}
