//! ADB module — device communication via `adb_client` crate.

mod adb_manager;

pub use adb_manager::{validate_package_name, AdbDevice, AdbManager, AdbResult};
