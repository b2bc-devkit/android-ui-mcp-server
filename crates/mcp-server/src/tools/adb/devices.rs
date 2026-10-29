use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct DevicesTool;

impl DevicesTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for DevicesTool {
    fn name(&self) -> &str {
        "adb_devices"
    }

    fn description(&self) -> &str {
        "List all connected Android devices with their status (device, offline, unauthorized, etc.)"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {},
            "required": []
        })
    }

    async fn execute(&self, _args: &Value) -> ToolResult {
        log::trace!("[adb_devices] called with args: {_args:?}");
        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_devices] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        match manager.list_devices() {
            Ok(devices) => {
                log::debug!("[adb_devices] found {} device(s)", devices.len());
                let mut enriched = Vec::new();
                for d in &devices {
                    log::trace!(
                        "[adb_devices] processing device: serial={} state={}",
                        d.serial,
                        d.state
                    );
                    let mut entry = json!({
                        "serial": d.serial,
                        "state": d.state,
                    });
                    if d.state == "device" {
                        let result =
                            manager.shell(Some(&d.serial), "getprop ro.build.version.release");
                        if result.success {
                            if let Some(output) = result.output {
                                let version = output.trim();
                                if !version.is_empty() {
                                    log::debug!(
                                        "[adb_devices] device {} android version: {}",
                                        d.serial,
                                        version
                                    );
                                    entry["androidVersion"] = json!(version);
                                }
                            }
                        } else {
                            log::warn!(
                                "[adb_devices] failed to get Android version for device {}: {:?}",
                                d.serial,
                                result.error
                            );
                        }
                    }
                    enriched.push(entry);
                }

                let mut data = serde_json::Map::new();
                data.insert("deviceCount".into(), json!(devices.len()));
                data.insert("devices".into(), json!(enriched));
                log::trace!("[adb_devices] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[adb_devices] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
