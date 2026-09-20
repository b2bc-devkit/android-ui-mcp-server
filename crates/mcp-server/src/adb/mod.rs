//! ADB module — device communication via `adb_client` crate.

mod adb_manager;

pub use adb_manager::{AdbDevice, AdbManager, AdbResult, validate_package_name};
