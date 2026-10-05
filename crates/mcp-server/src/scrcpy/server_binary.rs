//! Scrcpy server binary provisioning.
//!
//! Mirrors `src/scrcpy/scrcpyServerBinary.ts`. The scrcpy server `.jar` is
//! downloaded once from the official Genymobile/scrcpy GitHub release and
//! cached under `~/.android-mcp-server/scrcpy-server-v{version}.jar`.

use std::path::PathBuf;

/// Version of the scrcpy server jar (matches the TS implementation).
pub const SCRCPY_SERVER_VERSION: &str = "3.1";

/// Remote path on the device where the server jar is pushed.
pub const SCRCPY_SERVER_REMOTE_PATH: &str = "/data/local/tmp/scrcpy-server.jar";

/// Server class name (Genymobile's official entry point).
pub const SCRCPY_SERVER_CLASS_NAME: &str = "com.genymobile.scrcpy.Server";

/// Absolute path to the cached scrcpy-server jar.
pub fn server_jar_path() -> PathBuf {
    crate::runtime_assets::data_dir().join(format!("scrcpy-server-v{SCRCPY_SERVER_VERSION}.jar"))
}

/// Official GitHub release asset URL for the scrcpy server jar.
pub fn server_jar_download_url() -> String {
    format!(
        "https://github.com/Genymobile/scrcpy/releases/download/v{SCRCPY_SERVER_VERSION}/scrcpy-server-v{SCRCPY_SERVER_VERSION}"
    )
}

/// Ensure the scrcpy server jar is downloaded and cached locally.
/// Returns the absolute local path to the jar.
pub fn ensure_server_binary() -> Result<PathBuf, String> {
    let dest = server_jar_path();
    crate::runtime_assets::download_cached(&dest, &server_jar_download_url())?;
    Ok(dest)
}

/// Read the cached scrcpy server jar into memory, downloading it first if needed.
pub fn read_server_binary() -> Result<Vec<u8>, String> {
    let path = ensure_server_binary()?;
    std::fs::read(&path).map_err(|e| format!("Failed to read {}: {e}", path.display()))
}
