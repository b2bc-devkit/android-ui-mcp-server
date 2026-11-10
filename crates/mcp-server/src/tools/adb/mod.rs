//! ADB tools — 22 tools for Android device management via ADB.

use crate::tools::registry::ToolRegistry;
use std::sync::Arc;

mod app_logs;
mod broadcast_intent;
mod clear_app_data;
mod devices;
mod forward_port;
mod get_app_info;
mod get_memory_usage;
mod get_permissions;
mod hot_reload;
mod install;
mod logcat;
mod pull;
mod push;
mod reverse_port;
mod run_as_shell;
mod screenshot;
mod set_permission;
mod shell;
mod start_activity;
mod uninstall;
mod wifi_connect;
mod wifi_disconnect;

/// Register all 22 ADB tools into the registry.
pub fn register_all(registry: &mut ToolRegistry) {
    registry.register(Arc::new(devices::DevicesTool::new()));
    registry.register(Arc::new(shell::ShellTool::new()));
    registry.register(Arc::new(screenshot::ScreenshotTool::new()));
    registry.register(Arc::new(install::InstallTool::new()));
    registry.register(Arc::new(uninstall::UninstallTool::new()));
    registry.register(Arc::new(push::PushTool::new()));
    registry.register(Arc::new(pull::PullTool::new()));
    registry.register(Arc::new(logcat::LogcatTool::new()));
    registry.register(Arc::new(forward_port::ForwardPortTool::new()));
    registry.register(Arc::new(reverse_port::ReversePortTool::new()));
    registry.register(Arc::new(wifi_connect::WifiConnectTool::new()));
    registry.register(Arc::new(wifi_disconnect::WifiDisconnectTool::new()));
    registry.register(Arc::new(start_activity::StartActivityTool::new()));
    registry.register(Arc::new(get_app_info::GetAppInfoTool::new()));
    registry.register(Arc::new(get_permissions::GetPermissionsTool::new()));
    registry.register(Arc::new(set_permission::SetPermissionTool::new()));
    registry.register(Arc::new(get_memory_usage::GetMemoryUsageTool::new()));
    registry.register(Arc::new(clear_app_data::ClearAppDataTool::new()));
    registry.register(Arc::new(broadcast_intent::BroadcastIntentTool::new()));
    registry.register(Arc::new(run_as_shell::RunAsShellTool::new()));
    registry.register(Arc::new(app_logs::AppLogsTool::new()));
    registry.register(Arc::new(hot_reload::HotReloadTool::new()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `register_all` wires every one of the 22 ADB tools into a registry.
    /// Registration also builds each tool's `definition()` — which calls
    /// `name()`, `description()` and `input_schema()` — so this exercises
    /// the metadata methods of every ADB tool as well.
    #[test]
    fn register_all_registers_all_22_adb_tools() {
        let mut registry = ToolRegistry::new();
        register_all(&mut registry);
        for name in [
            "adb_app_logs",
            "adb_broadcast_intent",
            "adb_clear_app_data",
            "adb_devices",
            "adb_forward_port",
            "adb_get_app_info",
            "adb_get_memory_usage",
            "adb_get_permissions",
            "adb_hot_reload",
            "adb_install",
            "adb_logcat",
            "adb_pull",
            "adb_push",
            "adb_reverse_port",
            "adb_run_as_shell",
            "adb_screenshot",
            "adb_set_permission",
            "adb_shell",
            "adb_start_activity",
            "adb_uninstall",
            "adb_wifi_connect",
            "adb_wifi_disconnect",
        ] {
            // `unwrap_or_else(|| panic!(..))` would leave a never-executed
            // closure region on this line (an uncovered-line phantom in the
            // LCOV report), so assert first and unwrap afterwards instead.
            let definition = registry.definition(name);
            assert!(definition.is_some(), "missing tool definition for {name}");
            let definition = definition.unwrap();
            assert_eq!(definition.name, name);
            assert_ne!(definition.description, "");
            assert_eq!(definition.input_schema["type"], serde_json::json!("object"));
        }
    }
}
