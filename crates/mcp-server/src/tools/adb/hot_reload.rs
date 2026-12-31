use crate::adb::{AdbManager, validate_package_name};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct HotReloadTool;

impl HotReloadTool {
    pub(super) fn new() -> Self {
        Self
    }
}

/// In-memory cache of the last `apkPath` per package, for the lifetime of
/// the MCP server process — the documented repeat-call optimization.
fn apk_cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// The most recently reloaded package — the documented bare-call fallback.
fn last_package() -> &'static std::sync::Mutex<Option<String>> {
    static LAST: std::sync::OnceLock<std::sync::Mutex<Option<String>>> = std::sync::OnceLock::new();
    LAST.get_or_init(|| std::sync::Mutex::new(None))
}

const REMOTE_HOT_APK: &str = "/data/local/tmp/mcp_hot_reload.apk";

#[async_trait::async_trait]
impl McpTool for HotReloadTool {
    fn name(&self) -> &str {
        "adb_hot_reload"
    }

    fn description(&self) -> &str {
        "Hot reload a rebuilt APK, preserving app data and permissions. \
         Installs the new APK over the existing installation, then restarts \
         the app. The apkPath is cached per package for the server session: \
         after the first call you can omit it."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name to reload. Optional after the first call — the last used package is cached for the server session" },
                "apkPath": { "type": "string", "description": "Local path to the rebuilt APK. Optional after the first call — the last used path per package is cached for the server session" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_hot_reload] called with args: {args:?}");
        let arg_package = args
            .get("package")
            .and_then(serde_json::Value::as_str)
            .filter(|p| !p.is_empty())
            .map(str::to_string);
        let cached_package = last_package()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let Some(package) = arg_package.or(cached_package) else {
            log::error!("[adb_hot_reload] package is required");
            return ToolResult::err("package is required on the first hot reload call");
        };
        if let Err(e) = validate_package_name(&package) {
            log::error!("[adb_hot_reload] error: {e:?}");
            return ToolResult::err(e);
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        // Resolve the APK path: explicit argument wins, then the session
        // cache. Neither → the caller must supply one at least once.
        let arg_path = args
            .get("apkPath")
            .and_then(serde_json::Value::as_str)
            .filter(|p| !p.is_empty())
            .map(str::to_string);
        let cached = apk_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&package)
            .cloned();
        let Some(apk_path) = arg_path.or(cached) else {
            log::error!("[adb_hot_reload] apkPath is required on first call");
            return ToolResult::err(
                "apkPath is required on the first hot reload call for this package",
            );
        };
        if !std::path::Path::new(&apk_path).is_file() {
            log::error!("[adb_hot_reload] apk not found: {apk_path}");
            return ToolResult::err(format!("APK not found: {apk_path}"));
        }

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_hot_reload] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // The package must already be installed: hot reload means swapping a
        // rebuild of the SAME app. Installing the APK would otherwise
        // silently succeed even when the caller mistyped the package (the
        // APK's manifest package gets reinstalled instead), masking the
        // mistake behind a vacuous success.
        let path_check = manager.shell(serial, &format!("pm path {package}"));
        if !path_check.success
            || !path_check
                .output
                .as_deref()
                .unwrap_or_default()
                .contains("package:")
        {
            log::error!("[adb_hot_reload] package not installed: {package}");
            return ToolResult::err(format!(
                "Package '{package}' is not installed on the device — hot reload requires an existing installation"
            ));
        }

        // Install the APK over the existing installation: push to a
        // deterministic remote path, then `pm install -r` (replace, keeping
        // app data and permissions).
        let push = manager.push(serial, &apk_path, REMOTE_HOT_APK);
        if !push.success {
            let error = push.error.unwrap_or_else(|| "push failed".to_string());
            log::error!("[adb_hot_reload] push failed: {error}");
            return ToolResult::err(format!("push APK failed: {error}"));
        }
        let mut install_output = String::new();
        let mut install_ok = false;
        for flags in ["-r -t -g", "-r -t", "-r"] {
            let result =
                manager.shell(serial, &format!("pm install {flags} {REMOTE_HOT_APK} 2>&1"));
            install_output = result.output.unwrap_or_default();
            install_ok = result.success && install_output.contains("Success");
            if install_ok {
                break;
            }
        }
        let _ = manager.shell(serial, &format!("rm -f {REMOTE_HOT_APK}"));
        if !install_ok {
            log::error!("[adb_hot_reload] install failed: {}", install_output.trim());
            return ToolResult::err(format!("install failed: {}", install_output.trim()));
        }

        // Restart the app: force-stop, then relaunch through monkey (the
        // standard launcher-intent dispatcher).
        let stop = manager.shell(serial, &format!("am force-stop {package}"));
        if !stop.success {
            log::debug!("[adb_hot_reload] force-stop failed for {package}");
        }
        let launch = manager.shell(
            serial,
            &format!("monkey -p {package} -c android.intent.category.LAUNCHER 1 2>&1"),
        );
        let relaunched = launch.success
            && !launch
                .output
                .as_deref()
                .unwrap_or_default()
                .contains("Error");

        // Only now cache the path — a failed reload must not poison the cache
        // with an APK that never installed.
        apk_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(package.clone(), apk_path.clone());
        *last_package()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(package.clone());

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(true));
        data.insert("package".into(), json!(package));
        data.insert("apkPath".into(), json!(apk_path));
        data.insert("installed".into(), json!(true));
        data.insert("relaunched".into(), json!(relaunched));
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        log::trace!("[adb_hot_reload] completed successfully");
        ToolResult::ok(data)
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

    fn temp_apk(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "adb_hot_reload_test_{name}_{}.apk",
            std::process::id()
        ));
        std::fs::write(&path, b"fake-apk-bytes").expect("write temp apk");
        path
    }

    #[tokio::test]
    async fn requires_and_validates_package() {
        let tool = HotReloadTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(
            result.error.as_deref(),
            Some("package is required on the first hot reload call")
        );

        let result = tool.execute(&json!({"package": "bad pkg"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid package name"));
    }

    #[tokio::test]
    async fn requires_apk_path_on_first_call() {
        let tool = HotReloadTool::new();
        // Unique package name so no other test's cache entry can satisfy it.
        let result = tool
            .execute(&json!({"package": "com.test.nevercached"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("apkPath is required"));
    }

    #[tokio::test]
    async fn fails_for_missing_apk_file() {
        let tool = HotReloadTool::new();
        let result = tool
            .execute(&json!({
                "package": "com.test.missingapk",
                "apkPath": "C:/definitely/not/here-xyz.apk",
            }))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("APK not found"));
    }

    #[tokio::test]
    async fn installs_restarts_and_caches_path() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("pm path", "package:/data/app/x/base.apk\n");
        fake.shell_text("pm install", "Success\n");
        let apk = temp_apk("cached");
        let tool = HotReloadTool::new();

        // First call with explicit path.
        let result = tool
            .execute(&json!({
                "package": "com.test.hotcached",
                "apkPath": apk.to_string_lossy(),
                "serial": "emu",
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["installed"], json!(true));
        assert_eq!(result.data["relaunched"], json!(true));
        assert!(fake.saw_request("pm install -r"));
        assert!(fake.saw_request("am force-stop com.test.hotcached"));
        assert!(fake.saw_request("monkey -p com.test.hotcached"));

        // Second call WITHOUT the path — served from the session cache.
        let result = tool
            .execute(&json!({"package": "com.test.hotcached", "serial": "emu"}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["apkPath"], json!(apk.to_string_lossy()));

        // Third call with NO package and NO path — both served from the
        // session caches, matching the documented bare-call workflow.
        let result = tool.execute(&json!({"serial": "emu"})).await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["package"], json!("com.test.hotcached"));

        let _ = std::fs::remove_file(&apk);
    }

    #[tokio::test]
    async fn surfaces_install_failure_and_skips_cache() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("pm path", "package:/data/app/x/base.apk\n");
        fake.on_shell(
            Some("emu"),
            "pm install",
            ShellReply::text("Failure [INSTALL_FAILED_INVALID_APK]\n"),
        );
        let apk = temp_apk("badapk");
        let tool = HotReloadTool::new();
        let result = tool
            .execute(&json!({
                "package": "com.test.badreload",
                "apkPath": apk.to_string_lossy(),
                "serial": "emu",
            }))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("install failed"));
        // The failed path must not have been cached: a retry without the
        // path reports the missing-path error, not the cached one.
        let retry = tool
            .execute(&json!({"package": "com.test.badreload", "serial": "emu"}))
            .await;
        assert!(!retry.success);
        assert!(retry.error.unwrap().contains("apkPath is required"));
        let _ = std::fs::remove_file(&apk);
    }

    #[tokio::test]
    async fn fails_for_not_installed_package() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        // pm path returns empty output for unknown packages.
        fake.shell_text("pm path", "\n");
        fake.shell_text("pm install", "Success\n");
        let apk = temp_apk("notinstalled");
        let tool = HotReloadTool::new();
        let result = tool
            .execute(&json!({
                "package": "com.test.ghost",
                "apkPath": apk.to_string_lossy(),
                "serial": "emu",
            }))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("not installed"));
        let _ = std::fs::remove_file(&apk);
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let apk = temp_apk("managerfail");
        let tool = HotReloadTool::new();
        let result = tool
            .execute(&json!({
                "package": "com.example.app",
                "apkPath": apk.to_string_lossy(),
            }))
            .await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
        let _ = std::fs::remove_file(&apk);
    }
}
