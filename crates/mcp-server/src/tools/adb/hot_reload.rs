use crate::adb::{AdbManager, validate_package_name};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct HotReloadTool;

impl HotReloadTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for HotReloadTool {
    fn name(&self) -> &str {
        "adb_hot_reload"
    }

    fn description(&self) -> &str {
        "Trigger a hot reload for a running app by broadcasting a RELOAD intent."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name to reload" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["package"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_hot_reload] called with args: {args:?}");
        let package = match args.get("package").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_hot_reload] package is required");
                return ToolResult::err("package is required");
            }
        };
        if let Err(e) = validate_package_name(package) {
            log::error!("[adb_hot_reload] error: {e:?}");
            return ToolResult::err(e);
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_hot_reload] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let command = format!("am broadcast -a com.{package}.RELOAD");
        let result = manager.shell(serial, &command);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_hot_reload] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_hot_reload] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb/EnvGuard/fake_adb_lock are RAII guards that must stay alive for the whole test"
    )]
    use super::*;
    use crate::testutil::{FakeAdb, FakeDevice, ShellReply};
    use serde_json::json;

    #[tokio::test]
    async fn requires_and_validates_package() {
        let tool = HotReloadTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("package is required"));

        let result = tool.execute(&json!({"package": "bad pkg"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid package name"));
    }

    #[tokio::test]
    async fn broadcasts_reload_intent() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        // The tool builds `am broadcast -a com.{package}.RELOAD` — the `com.`
        // prefix is added unconditionally, so `com.example.app` becomes
        // `com.com.example.app.RELOAD` on the wire.
        fake.shell_text("example.app.RELOAD", "done\n");
        fake.on_shell(
            Some("emu"),
            "bad.app.RELOAD",
            ShellReply::fail("broadcast failed"),
        );
        let tool = HotReloadTool::new();

        let result = tool
            .execute(&json!({"package": "com.example.app", "serial": "emu"}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["output"], json!("done\n"));
        assert_eq!(result.data["serial"], json!("emu"));

        let result = tool
            .execute(&json!({"package": "com.bad.app", "serial": "emu"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("broadcast failed"));
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = HotReloadTool::new();
        let result = tool.execute(&json!({"package": "com.example.app"})).await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
