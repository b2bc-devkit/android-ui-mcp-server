use crate::adb::{AdbManager, validate_package_name};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct UninstallTool;

impl UninstallTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for UninstallTool {
    fn name(&self) -> &str {
        "adb_uninstall"
    }

    fn description(&self) -> &str {
        "Uninstall an app from the connected Android device."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name of the app to uninstall" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" },
                "keepData": { "type": "boolean", "description": "If true, keep data and cache directories (pm uninstall -k)" }
            },
            "required": ["package"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_uninstall] called with args: {args:?}");
        let package = match args.get("package").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_uninstall] package is required");
                return ToolResult::err("package is required");
            }
        };

        let serial = args.get("serial").and_then(serde_json::Value::as_str);
        let keep_data = args
            .get("keepData")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_uninstall] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // Always use the safe adb_client API (manager.uninstall) which handles
        // the uninstall via the ADB protocol — never pass package through
        // shell to prevent command injection.
        // Note: adb_client's uninstall API doesn't expose the -k flag directly,
        // so if keep_data is true, we fall back to shell with validated input.
        let result = if keep_data {
            // Validate package name to prevent command injection.
            if let Err(e) = validate_package_name(package) {
                log::error!("[adb_uninstall] error: {e:?}");
                return ToolResult::err(e);
            }
            manager.shell(serial, &format!("pm uninstall -k {package}"))
        } else {
            manager.uninstall(serial, package)
        };

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_uninstall] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_uninstall] command failed: {:?}", result.error);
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
    async fn requires_package() {
        let tool = UninstallTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("package is required"));

        let result = tool.execute(&json!({"package": ""})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("package is required"));
    }

    #[tokio::test]
    async fn uninstalls_via_protocol_and_keep_data_via_shell() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("pm uninstall -k com.example.app", "Success\n");
        fake.on_shell(
            Some("emu"),
            "pm uninstall -k com.fail.app",
            ShellReply::fail("uninstall failed"),
        );
        let tool = UninstallTool::new();

        // keepData=false → adb_client uninstall protocol.
        let result = tool
            .execute(&json!({"package": "com.example.app", "serial": "emu"}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["success"], json!(true));
        assert_eq!(result.data["serial"], json!("emu"));

        // keepData=true → `pm uninstall -k` shell path.
        let result = tool
            .execute(&json!({
                "package": "com.example.app",
                "serial": "emu",
                "keepData": true,
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["output"], json!("Success\n"));

        // keepData + shell failure.
        let result = tool
            .execute(&json!({
                "package": "com.fail.app",
                "serial": "emu",
                "keepData": true,
            }))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("uninstall failed"));
    }

    #[tokio::test]
    async fn keep_data_rejects_invalid_package() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let tool = UninstallTool::new();
        let result = tool
            .execute(&json!({"package": "bad;pkg", "keepData": true}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid package name"));
    }

    #[tokio::test]
    async fn fails_when_device_unreachable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let tool = UninstallTool::new();
        let result = tool
            .execute(&json!({"package": "com.example.app", "serial": "nope"}))
            .await;
        assert!(!result.success);
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = UninstallTool::new();
        let result = tool.execute(&json!({"package": "com.example.app"})).await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
