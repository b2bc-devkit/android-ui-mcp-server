//! ADB module — device communication via `adb_client` crate.

mod adb_manager;
mod wireless_recovery;

pub use adb_manager::{
    AdbDevice, AdbManager, AdbResult, MdnsService, is_valid_serial, validate_package_name,
};
pub(crate) use adb_manager::{
    PairFailure, adb_binary_path, adb_with_server_repair, choose_connect_endpoint,
    classify_pair_failure, explicit_endpoint_ip, is_mdns_connect_serial, mdns_connect_endpoint,
    mdns_connect_instance, parse_pair_guid, tcp_endpoint_open, track_devices,
};
#[cfg(test)]
pub(crate) use adb_manager::{
    adb_new_fail_after, adb_new_fail_next, adb_new_hook_clear, adb_new_panic_after,
    adb_pull_result_next, adb_shell_panic_clear, adb_shell_panic_next, adb_shell_result_after,
    adb_shell_result_next,
};
pub(crate) use wireless_recovery::{
    WirelessReconnectPlan, WirelessRecoveryState, canonical_mdns_instance,
};
