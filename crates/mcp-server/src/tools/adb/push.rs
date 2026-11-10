use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct PushTool;

impl PushTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PushTool {
    fn name(&self) -> &str {
        "adb_push"
    }

    fn description(&self) -> &str {
        "Push a local file to the connected Android device."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "localPath": { "type": "string", "description": "Local path of the file to push" },
                "remotePath": { "type": "string", "description": "Destination path on the device" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["localPath", "remotePath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_push] called with args: {args:?}");
        let local_path = match args.get("localPath").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_push] localPath is required");
                return ToolResult::err("localPath is required");
            }
        };
        let remote_path = match args.get("remotePath").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_push] remotePath is required");
                return ToolResult::err("remotePath is required");
            }
        };

        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_push] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.push(serial, local_path, remote_path);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_push] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_push] command failed: {:?}", result.error);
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

    fn temp_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("adb_push_test_{name}_{}", uuid::Uuid::new_v4()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[tokio::test]
    async fn requires_local_and_remote_paths() {
        let tool = PushTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("localPath is required"));

        let result = tool.execute(&json!({"localPath": "/tmp/a"})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("remotePath is required"));

        let result = tool
            .execute(&json!({"localPath": "", "remotePath": "/data/x"}))
            .await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("localPath is required"));
    }

    #[tokio::test]
    async fn pushes_file_to_device() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let local = temp_file("push.bin", b"push-payload");
        let tool = PushTool::new();
        let result = tool
            .execute(&json!({
                "localPath": local.to_str().unwrap(),
                "remotePath": "/data/local/tmp/push.bin",
                "serial": "emu",
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["success"], json!(true));
        assert_eq!(result.data["serial"], json!("emu"));
        assert_eq!(
            fake.pushed_file("/data/local/tmp/push.bin").as_deref(),
            Some(&b"push-payload"[..])
        );
        let _ = std::fs::remove_file(&local);
    }

    #[tokio::test]
    async fn fails_when_local_file_missing() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let tool = PushTool::new();
        let result = tool
            .execute(&json!({
                "localPath": "/definitely/missing/push.bin",
                "remotePath": "/data/x",
            }))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Failed to open local file"));
    }

    #[tokio::test]
    async fn fails_when_device_unreachable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let local = temp_file("push2.bin", b"x");
        let tool = PushTool::new();
        let result = tool
            .execute(&json!({
                "localPath": local.to_str().unwrap(),
                "remotePath": "/data/x",
                "serial": "nope",
            }))
            .await;
        assert!(!result.success);
        let _ = std::fs::remove_file(&local);
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let local = temp_file("push3.bin", b"x");
        crate::adb::adb_new_fail_next();
        let tool = PushTool::new();
        let result = tool
            .execute(&json!({
                "localPath": local.to_str().unwrap(),
                "remotePath": "/data/x",
            }))
            .await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
        let _ = std::fs::remove_file(&local);
    }
}
