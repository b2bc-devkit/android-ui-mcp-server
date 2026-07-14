use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct DevicesTool;

impl DevicesTool {
    pub fn new() -> Self {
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
        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => return ToolResult::err(e),
        };

        match manager.list_devices() {
            Ok(devices) => {
                let mut enriched = Vec::new();
                for d in &devices {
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
                                    entry["androidVersion"] = json!(version);
                                }
                            }
                        }
                    }
                    enriched.push(entry);
                }

                let mut data = serde_json::Map::new();
                data.insert("deviceCount".into(), json!(devices.len()));
                data.insert("devices".into(), json!(enriched));
                ToolResult::ok(data)
            }
            Err(e) => ToolResult::err(e),
        }
    }
}
