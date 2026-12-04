//! ADB module — device communication via `adb_client` crate.

mod adb_manager;

pub use adb_manager::{AdbDevice, AdbManager, AdbResult, MdnsService, validate_package_name};
pub(crate) use adb_manager::{
    adb_binary_path, is_mdns_connect_serial, mdns_connect_endpoint, track_devices,
};
#[cfg(test)]
pub(crate) use adb_manager::{
    adb_new_fail_after, adb_new_fail_next, adb_new_hook_clear, adb_new_panic_after,
    adb_pull_result_next, adb_shell_panic_clear, adb_shell_panic_next, adb_shell_result_after,
    adb_shell_result_next,
};
