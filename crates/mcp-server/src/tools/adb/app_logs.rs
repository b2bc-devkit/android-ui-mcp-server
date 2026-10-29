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
