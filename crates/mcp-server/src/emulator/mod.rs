//! Emulator module — AVD management via Android SDK command-line tools.

mod cache;
mod emulator_manager;

pub use cache::{spawn_emulator_broadcaster, EmulatorCache};
pub use emulator_manager::{
    create_avd, delete_avd, find_java_17_plus, install_system_image,
    install_system_image_streaming, list_avds, list_device_profiles, list_system_images,
    rename_avd, start_avd, stop_avd, DeviceProfile, EmulatorAvd, SystemImage,
};
