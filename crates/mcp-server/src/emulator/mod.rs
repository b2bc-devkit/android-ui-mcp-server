//! Emulator module — AVD management via Android SDK command-line tools.

mod cache;
mod emulator_manager;

pub use cache::{EmulatorCache, spawn_emulator_broadcaster};
pub use emulator_manager::{
    DeviceProfile, EmulatorAvd, SystemImage, create_avd, delete_avd, find_java_17_plus,
    install_system_image, install_system_image_streaming, known_emulator_serials, list_avds,
    list_device_profiles, list_system_images, rename_avd, start_avd, stop_avd,
    wait_for_emulator_boot,
};
pub(crate) use emulator_manager::{sdk_root, set_share_host_internet};
