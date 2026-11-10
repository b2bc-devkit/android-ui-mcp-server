use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct PullTool;

impl PullTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PullTool {
    fn name(&self) -> &str {
        "adb_pull"
    }

    fn description(&self) -> &str {
        "Pull a file from the connected Android device to the local machine."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "remotePath": { "type": "string", "description": "Path of the file on the device to pull" },
                "localPath": { "type": "string", "description": "Destination path on the local machine" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["remotePath", "localPath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_pull] called with args: {args:?}");
        let remote_path = match args.get("remotePath").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_pull] remotePath is required");
                return ToolResult::err("remotePath is required");
            }
        };
        let local_path = match args.get("localPath").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_pull] localPath is required");
                return ToolResult::err("localPath is required");
            }
        };

        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_pull] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.pull(serial, remote_path, local_path);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_pull] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_pull] command failed: {:?}", result.error);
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
    use crate::testutil::{FakeAdb, FakeDevice};
    use serde_json::json;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("adb_pull_test_{name}_{}", uuid::Uuid::new_v4()))
    }

    #[tokio::test]
    async fn requires_remote_and_local_paths() {
        let tool = PullTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("remotePath is required"));

        let result = tool.execute(&json!({"remotePath": "/sdcard/a"})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("localPath is required"));
    }

    #[tokio::test]
    async fn pulls_file_from_device() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.seed_file("/sdcard/pull.bin", b"pull-payload");
        let local = temp_path("out.bin");
        let tool = PullTool::new();
        let result = tool
            .execute(&json!({
                "remotePath": "/sdcard/pull.bin",
                "localPath": local.to_str().unwrap(),
                "serial": "emu",
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["serial"], json!("emu"));
        assert_eq!(std::fs::read(&local).unwrap(), b"pull-payload");
        let _ = std::fs::remove_file(&local);
    }

    #[tokio::test]
    async fn fails_when_remote_file_missing() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let local = temp_path("out2.bin");
        let tool = PullTool::new();
        let result = tool
            .execute(&json!({
                "remotePath": "/sdcard/missing.bin",
                "localPath": local.to_str().unwrap(),
            }))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("pull:"));
        let _ = std::fs::remove_file(&local);
    }

    #[tokio::test]
    async fn fails_when_local_path_unwritable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let bad = std::env::temp_dir()
            .join("adb_pull_no_such_dir_xyz")
            .join("out.bin");
        let tool = PullTool::new();
        let result = tool
            .execute(&json!({
                "remotePath": "/sdcard/x",
                "localPath": bad.to_str().unwrap(),
            }))
            .await;
        assert!(!result.success);
        assert!(
            result
                .error
                .unwrap()
                .contains("Failed to create local file")
        );
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = PullTool::new();
        let result = tool
            .execute(&json!({
                "remotePath": "/sdcard/x",
                "localPath": temp_path("out3.bin").to_str().unwrap(),
            }))
            .await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
