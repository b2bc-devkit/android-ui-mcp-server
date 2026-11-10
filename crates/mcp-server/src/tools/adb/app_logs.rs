use crate::adb::{AdbManager, validate_package_name};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct AppLogsTool;

impl AppLogsTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for AppLogsTool {
    fn name(&self) -> &str {
        "adb_app_logs"
    }

    fn description(&self) -> &str {
        "Retrieve recent logcat lines for a specific app, filtered by its PID."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name whose logs to retrieve" },
                "count": { "type": "number", "description": "Number of recent log lines to retrieve (default 100)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["package"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_app_logs] called with args: {args:?}");
        let package = match args.get("package").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_app_logs] package is required");
                return ToolResult::err("package is required");
            }
        };
        if let Err(e) = validate_package_name(package) {
            log::error!("[adb_app_logs] error: {e:?}");
            return ToolResult::err(e);
        }
        let count = args
            .get("count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(100);
        let serial = args.get("serial").and_then(serde_json::Value::as_str);
        log::debug!("[adb_app_logs] package={package} count={count} serial={serial:?}");

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_app_logs] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // First, resolve the PID for the package.
        log::debug!("[adb_app_logs] resolving PID for package '{package}'");
        let pid_result = manager.shell(serial, &format!("pidof {package}"));
        let pid = match &pid_result.output {
            Some(o) if pid_result.success => o.trim().to_string(),
            _ => {
                log::error!(
                    "[adb_app_logs] could not determine PID for {package}; is the app running?"
                );
                return ToolResult::err(format!(
                    "Could not determine PID for {package}; is the app running?"
                ));
            }
        };
        if pid.is_empty() {
            log::error!("[adb_app_logs] empty PID returned for {package}; is the app running?");
            return ToolResult::err(format!(
                "Could not determine PID for {package}; is the app running?"
            ));
        }
        // pidof may return multiple PIDs separated by spaces; logcat --pid
        // accepts only one. Take the first and validate it's numeric.
        let pid = pid.split_whitespace().next().unwrap_or("");
        if pid.is_empty() || !pid.chars().all(|c| c.is_ascii_digit()) {
            log::error!("[adb_app_logs] Invalid PID from pidof: {pid}");
            return ToolResult::err(format!("Invalid PID from pidof: {pid}"));
        }

        log::debug!("[adb_app_logs] resolved PID={pid}, fetching {count} log lines");
        let result = manager.shell(serial, &format!("logcat -d --pid={pid} -t {count}"));

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        data.insert("pid".into(), json!(pid));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_app_logs] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_app_logs] command failed: {:?}", result.error);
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
        let tool = AppLogsTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("package is required"));

        let result = tool.execute(&json!({"package": "bad;pkg"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid package name"));
    }

    #[tokio::test]
    async fn resolves_first_pid_and_fetches_logs() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        // pidof may return several PIDs — the first numeric one wins.
        fake.shell_text("pidof com.example.app", "1234 5678\n");
        fake.shell_text("logcat -d --pid=1234 -t 50", "log-line-1\nlog-line-2\n");
        let tool = AppLogsTool::new();
        let result = tool
            .execute(&json!({
                "package": "com.example.app",
                "count": 50,
                "serial": "emu",
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["pid"], json!("1234"));
        assert_eq!(result.data["output"], json!("log-line-1\nlog-line-2\n"));
        assert_eq!(result.data["serial"], json!("emu"));
    }

    #[tokio::test]
    async fn pid_resolution_failures() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        // Empty pidof output → "Could not determine PID".
        fake.shell_text("pidof com.empty.app", "   \n");
        // pidof request failure → same error via the `_` match arm.
        fake.on_shell(
            Some("emu"),
            "pidof com.fail.app",
            ShellReply::fail("pidof exploded"),
        );
        // Non-numeric pid → "Invalid PID".
        fake.shell_text("pidof com.badpid.app", "notapid\n");
        let tool = AppLogsTool::new();

        let result = tool
            .execute(&json!({"package": "com.empty.app", "serial": "emu"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Could not determine PID"));

        let result = tool
            .execute(&json!({"package": "com.fail.app", "serial": "emu"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Could not determine PID"));

        let result = tool
            .execute(&json!({"package": "com.badpid.app", "serial": "emu"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid PID"));
    }

    #[tokio::test]
    async fn logcat_failure_after_pid_resolution() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("pidof com.example.app", "4321\n");
        fake.on_shell(
            Some("emu"),
            "logcat -d --pid=4321",
            ShellReply::fail("logcat died"),
        );
        let tool = AppLogsTool::new();
        let result = tool
            .execute(&json!({"package": "com.example.app", "serial": "emu"}))
            .await;
        assert!(!result.success);
        assert_eq!(result.data["pid"], json!("4321"));
        assert!(result.error.unwrap().contains("logcat died"));
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = AppLogsTool::new();
        let result = tool.execute(&json!({"package": "com.example.app"})).await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
