use crate::adb::{AdbManager, validate_package_name};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct GetPermissionsTool;

impl GetPermissionsTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetPermissionsTool {
    fn name(&self) -> &str {
        "adb_get_permissions"
    }

    fn description(&self) -> &str {
        "Get the permissions declared and used by an app (parsed from `dumpsys package`)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name to inspect" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["package"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_get_permissions] called with args: {args:?}");
        let package = match args.get("package").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_get_permissions] package is required");
                return ToolResult::err("package is required");
            }
        };
        if let Err(e) = validate_package_name(package) {
            log::error!("[adb_get_permissions] error: {e:?}");
            return ToolResult::err(e);
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_get_permissions] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.shell(serial, &format!("dumpsys package {package}"));

        // Parse the dumpsys output for permission groups.
        let mut requested_permissions: Vec<String> = Vec::new();
        let mut install_permissions: Vec<String> = Vec::new();
        let mut runtime_permissions: Vec<String> = Vec::new();
        if let Some(output) = &result.output {
            let mut in_requested = false;
            let mut in_install = false;
            let mut in_runtime = false;
            for line in output.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("requested permissions:") {
                    in_requested = true;
                    in_install = false;
                    in_runtime = false;
                    continue;
                }
                if trimmed.starts_with("install permissions:") {
                    in_requested = false;
                    in_install = true;
                    in_runtime = false;
                    continue;
                }
                if trimmed.starts_with("runtime permissions:") {
                    in_requested = false;
                    in_install = false;
                    in_runtime = true;
                    continue;
                }
                // Any other section header (non-indented) resets state.
                if !line.starts_with(' ') && !trimmed.is_empty() {
                    in_requested = false;
                    in_install = false;
                    in_runtime = false;
                    continue;
                }

                if (in_requested || in_install || in_runtime) && trimmed.is_empty() {
                    continue;
                }

                // Permission lines look like: "android.permission.INTERNET: granted=true"
                // or just "android.permission.INTERNET"
                if (in_requested || in_install || in_runtime)
                    && trimmed.starts_with("android.permission.")
                {
                    let perm = trimmed.split(':').next().unwrap_or(trimmed).trim();
                    if !perm.is_empty() {
                        if in_requested {
                            requested_permissions.push(perm.to_string());
                        } else if in_install {
                            install_permissions.push(perm.to_string());
                        } else if in_runtime {
                            runtime_permissions.push(perm.to_string());
                        }
                    }
                }
            }
        }

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        data.insert("requestedPermissions".into(), json!(requested_permissions));
        data.insert("installPermissions".into(), json!(install_permissions));
        data.insert("runtimePermissions".into(), json!(runtime_permissions));
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_get_permissions] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_get_permissions] command failed: {:?}", result.error);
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

    const DUMPSYS: &str = concat!(
        "Package [com.example.app]\n",
        "requested permissions:\n",
        "  android.permission.INTERNET\n",
        "  android.permission.CAMERA: granted=true\n",
        "  unrelated indented line\n",
        "\n",
        "install permissions:\n",
        "  android.permission.INTERNET\n",
        "\n",
        "runtime permissions:\n",
        "  android.permission.CAMERA\n",
        "  android.permission.LOCATION: granted=false\n",
        "SomeOtherSection:\n",
        "  android.permission.NOTCOLLECTED\n",
    );

    #[tokio::test]
    async fn requires_and_validates_package() {
        let tool = GetPermissionsTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("package is required"));

        let result = tool.execute(&json!({"package": "bad;pkg"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid package name"));
    }

    #[tokio::test]
    async fn parses_permission_sections() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("dumpsys package com.example.app", DUMPSYS);
        let tool = GetPermissionsTool::new();
        let result = tool
            .execute(&json!({"package": "com.example.app", "serial": "emu"}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(
            result.data["requestedPermissions"],
            json!(["android.permission.INTERNET", "android.permission.CAMERA"])
        );
        assert_eq!(
            result.data["installPermissions"],
            json!(["android.permission.INTERNET"])
        );
        assert_eq!(
            result.data["runtimePermissions"],
            json!(["android.permission.CAMERA", "android.permission.LOCATION"])
        );
        assert_eq!(result.data["serial"], json!("emu"));
        // NOTCOLLECTED sits under a non-permission section → excluded.
        let leaked = [
            result.data["requestedPermissions"].as_array().unwrap(),
            result.data["installPermissions"].as_array().unwrap(),
            result.data["runtimePermissions"].as_array().unwrap(),
        ]
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str())
        .any(|p| p == "android.permission.NOTCOLLECTED");
        assert!(!leaked);
    }

    #[tokio::test]
    async fn empty_output_and_shell_failure() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        // Success with empty output → empty permission lists.
        fake.shell_text("dumpsys package com.empty.app", "");
        // Request-level failure → no output → lists stay empty + error.
        fake.on_shell(
            Some("emu"),
            "dumpsys package com.fail.app",
            ShellReply::fail("dumpsys died"),
        );
        let tool = GetPermissionsTool::new();

        let result = tool
            .execute(&json!({"package": "com.empty.app", "serial": "emu"}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["requestedPermissions"], json!([]));
        assert_eq!(result.data["installPermissions"], json!([]));
        assert_eq!(result.data["runtimePermissions"], json!([]));

        let result = tool
            .execute(&json!({"package": "com.fail.app", "serial": "emu"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("dumpsys died"));
        assert_eq!(result.data["requestedPermissions"], json!([]));
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = GetPermissionsTool::new();
        let result = tool.execute(&json!({"package": "com.example.app"})).await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
