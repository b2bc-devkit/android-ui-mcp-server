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
pub(super) fn server_jar_download_url() -> String {
    format!(
        "https://github.com/Genymobile/scrcpy/releases/download/v{SCRCPY_SERVER_VERSION}/scrcpy-server-v{SCRCPY_SERVER_VERSION}"
    )
}

/// SHA-256 of `scrcpy-server-v3.1`, from the release's `SHA256SUMS.txt`.
const SCRCPY_SERVER_SHA256: &str =
    "958f0944a62f23b1f33a16e9eb14844c1a04b882ca175a738c16d23cb22b86c0";

/// Ensure the scrcpy server jar is downloaded and cached locally.
/// Returns the absolute local path to the jar.
/// # Errors
pub fn ensure_server_binary() -> Result<PathBuf, String> {
    let dest = server_jar_path();
    crate::runtime_assets::download_cached(
        &dest,
        &server_jar_download_url(),
        Some(SCRCPY_SERVER_SHA256),
    )?;
    Ok(dest)
}

/// Read the cached scrcpy server jar into memory, downloading it first if needed.
/// # Errors
pub fn read_server_binary() -> Result<Vec<u8>, String> {
    let path = ensure_server_binary()?;
    std::fs::read(&path).map_err(|e| format!("Failed to read {}: {e}", path.display()))
}
