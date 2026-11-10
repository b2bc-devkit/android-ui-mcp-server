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

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb/EnvGuard/fake_adb_lock are RAII guards that must stay alive for the whole test"
    )]
    use super::*;
    use crate::testutil::{FakeAdb, FakeDevice, ShellReply};
    use serde_json::json;
    use std::net::{Ipv4Addr, SocketAddrV4};

    /// Points `adb_server_addr()` at a dead port so `list_devices` fails at
    /// connect time; holds the fake-ADB lock for serialization.
    struct DeadAdb {
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl DeadAdb {
        fn new() -> Self {
            let lock = crate::testutil::fake_adb_lock();
            crate::testutil::set_adb_addr_override(Some(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1)));
            Self { _lock: lock }
        }
    }

    impl Drop for DeadAdb {
        fn drop(&mut self) {
            crate::testutil::set_adb_addr_override(None);
        }
    }

    #[tokio::test]
    async fn lists_devices_and_enriches_states() {
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready("emu-1"),
            FakeDevice::ready("emu-2"),
            FakeDevice::ready("emu-3"),
            FakeDevice {
                serial: "off-1".to_string(),
                state: "offline".to_string(),
                product: None,
                model: None,
                device_codename: None,
                transport_id: 0,
            },
        ]);
        // emu-1: version lookup succeeds with output.
        fake.on_shell(
            Some("emu-1"),
            "getprop ro.build.version.release",
            ShellReply::text("15\n"),
        );
        // emu-2: version lookup succeeds but empty → no androidVersion key.
        fake.on_shell(
            Some("emu-2"),
            "getprop ro.build.version.release",
            ShellReply::text("  \n"),
        );
        // emu-3: version lookup fails at request level.
        fake.on_shell(
            Some("emu-3"),
            "getprop ro.build.version.release",
            ShellReply::fail("no getprop"),
        );
        // off-1 is offline → shell is never invoked for it.

        let tool = DevicesTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(result.success, "{:?}", result.error);
        let devices = result.data["devices"].as_array().unwrap();
        assert_eq!(result.data["deviceCount"], json!(4));
        assert_eq!(devices.len(), 4);
        assert_eq!(devices[0]["serial"], json!("emu-1"));
        assert_eq!(devices[0]["androidVersion"], json!("15"));
        assert!(devices[1].get("androidVersion").is_none());
        assert!(devices[2].get("androidVersion").is_none());
        assert_eq!(devices[3]["state"], json!("offline"));
        assert!(devices[3].get("androidVersion").is_none());
    }

    #[tokio::test]
    async fn empty_device_list() {
        let _fake = FakeAdb::start_with(vec![]);
        let tool = DevicesTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["deviceCount"], json!(0));
        assert_eq!(result.data["devices"], json!([]));
    }

    #[tokio::test]
    async fn fails_when_server_unreachable() {
        let _dead = DeadAdb::new();
        let tool = DevicesTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("list_devices:"));
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = DevicesTool::new();
        let result = tool.execute(&json!({})).await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
