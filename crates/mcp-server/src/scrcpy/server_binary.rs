//! Scrcpy server binary provisioning.
//!
//! Mirrors `src/scrcpy/scrcpyServerBinary.ts`. The scrcpy server `.jar` is
//! downloaded once from the official Genymobile/scrcpy GitHub release and
//! cached under `~/.android-mcp-server/scrcpy-server-v{version}.jar`.

use std::path::{Path, PathBuf};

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
    fetch_server_jar(&dest)?;
    Ok(dest)
}

/// Fetch the server jar into `dest`.
///
/// Production: cached download from the official GitHub release with
/// SHA-256 verification ([`crate::runtime_assets::download_cached`]).
#[cfg(not(test))]
fn fetch_server_jar(dest: &Path) -> Result<(), String> {
    crate::runtime_assets::download_cached(
        dest,
        &server_jar_download_url(),
        Some(SCRCPY_SERVER_SHA256),
    )
}

/// Test double for [`fetch_server_jar`]: writes a small fake payload so the
/// push/read paths run end-to-end without network access. The payload is not
/// a real jar — nothing in tests executes it (the "device" is `FakeAdb`).
#[cfg(test)]
fn fetch_server_jar(dest: &Path) -> Result<(), String> {
    /// Fake jar bytes used by the test implementation.
    const TEST_JAR_BYTES: &[u8] = b"fake scrcpy-server jar for tests";
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    }
    std::fs::write(dest, TEST_JAR_BYTES)
        .map_err(|e| format!("Failed to write {}: {e}", dest.display()))
}

/// Read the cached scrcpy server jar into memory, downloading it first if needed.
/// # Errors
pub fn read_server_binary() -> Result<Vec<u8>, String> {
    let path = ensure_server_binary()?;
    read_jar_file(&path)
}

/// Read jar bytes from `path`, mapping I/O failures into a readable error.
fn read_jar_file(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "EnvGuard is an RAII guard that must stay alive for the whole test"
    )]
    use super::*;

    /// Point `data_dir()` at a shared temp HOME so the fake jar never lands
    /// in the developer's real `~/.android-mcp-server/`.
    fn test_home() -> PathBuf {
        let dir = std::env::temp_dir().join("android-mcp-server-scrcpy-test-home");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn server_jar_path_ends_with_versioned_name() {
        let mut env = crate::testutil::EnvGuard::new();
        let home = test_home();
        env.set("HOME", home.to_str().unwrap());
        env.set("USERPROFILE", home.to_str().unwrap());
        let path = server_jar_path();
        assert!(path.ends_with("scrcpy-server-v3.1.jar"));
        assert!(path.is_absolute());
    }

    #[test]
    fn download_url_points_at_github_release() {
        let url = server_jar_download_url();
        assert!(url.contains("Genymobile/scrcpy/releases/download/v3.1"));
        assert!(url.ends_with("scrcpy-server-v3.1"));
    }

    #[test]
    fn sha256_constant_is_64_hex_chars() {
        assert_eq!(SCRCPY_SERVER_SHA256.len(), 64);
        assert!(
            SCRCPY_SERVER_SHA256
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
    }

    #[test]
    fn ensure_and_read_server_binary_roundtrip() {
        let mut env = crate::testutil::EnvGuard::new();
        env.set("HOME", test_home().to_str().unwrap());
        env.set("USERPROFILE", test_home().to_str().unwrap());

        let path = ensure_server_binary().unwrap();
        assert!(path.exists());
        let bytes = read_server_binary().unwrap();
        assert_eq!(bytes, b"fake scrcpy-server jar for tests");
        // Second call hits the same cached path.
        assert_eq!(ensure_server_binary().unwrap(), path);
    }

    #[test]
    fn ensure_server_binary_surfaces_fetch_dir_failure() {
        // Unique HOME per run — the shared test_home() must not be poisoned
        // for the parallel tests that write the fake jar into it.
        let mut env = crate::testutil::EnvGuard::new();
        let home = std::env::temp_dir().join(format!(
            "scrcpy-fetch-err-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&home).unwrap();
        env.set("HOME", home.to_str().unwrap());
        env.set("USERPROFILE", home.to_str().unwrap());

        // Turn the data dir itself into a regular file so the test
        // fetch_server_jar's create_dir_all(parent) fails.
        let data_dir = crate::runtime_assets::data_dir();
        std::fs::write(&data_dir, b"not a directory").unwrap();
        let err = ensure_server_binary().unwrap_err();
        assert!(err.contains("Failed to create"), "{err}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn fetch_server_jar_parentless_dest_skips_dir_creation() {
        // A dest with no parent takes the if-let's else arm; the subsequent
        // write to a directory path fails, exercising the write error arm.
        let err = fetch_server_jar(Path::new("/")).unwrap_err();
        assert!(err.contains("Failed to write"), "{err}");
    }

    #[test]
    fn read_jar_file_missing_path_surfaces_read_error() {
        // `read_server_binary` can only reach `read_jar_file` after
        // `ensure_server_binary` wrote the file, so the I/O error arm is
        // exercised through the helper directly.
        let missing = std::env::temp_dir().join(format!(
            "android-mcp-server-missing-jar-{}-{}.jar",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let err = read_jar_file(&missing).unwrap_err();
        assert!(err.contains("Failed to read"), "{err}");
        // Success arm for symmetry.
        let ok_path = test_home().join("read-ok.jar");
        std::fs::write(&ok_path, b"jar").unwrap();
        assert_eq!(read_jar_file(&ok_path).unwrap(), b"jar");
    }

    #[test]
    fn read_server_binary_surfaces_ensure_failure() {
        // Same trick as the fetch-dir test: make data_dir a regular file so
        // `ensure_server_binary` fails and `read_server_binary`'s `?` fires.
        let mut env = crate::testutil::EnvGuard::new();
        let home = std::env::temp_dir().join(format!(
            "scrcpy-read-err-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&home).unwrap();
        env.set("HOME", home.to_str().unwrap());
        env.set("USERPROFILE", home.to_str().unwrap());
        let data_dir = crate::runtime_assets::data_dir();
        std::fs::write(&data_dir, b"not a directory").unwrap();
        let err = read_server_binary().unwrap_err();
        assert!(err.contains("Failed to create"), "{err}");
        let _ = std::fs::remove_dir_all(&home);
    }
}
