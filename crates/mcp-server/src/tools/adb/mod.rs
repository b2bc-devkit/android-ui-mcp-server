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
