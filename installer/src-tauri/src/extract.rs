// Zip extraction with progress reporting.
//
// Extracts the app-package.zip (either from Tauri resources for offline
// installer, or downloaded for online installer) to the user-chosen
// install path. Reports progress via Tauri events.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io;
use std::path::Path;
use tauri::{Emitter, Runtime, Window};
use zip::ZipArchive;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct ProgressPayload {
    pub(crate) phase: String,
    pub(crate) percent: u64,
    pub(crate) message: String,
    pub(crate) error: bool,
}

/// Emit a progress event to the frontend.
fn emit_progress<R: Runtime>(window: &Window<R>, phase: &str, percent: u64, message: &str) {
    let payload = ProgressPayload {
        phase: phase.to_string(),
        percent,
        message: message.to_string(),
        error: false,
    };
    let _ = window.emit("install-progress", &payload);
}

/// Extract a zip archive to the target directory.
/// Reports progress as percentage of files extracted.
pub(crate) fn extract_zip<R: Runtime>(
    zip_path: &Path,
    dest_dir: &Path,
    window: &Window<R>,
) -> Result<(), String> {
    log::info!(
        "Extracting {} to {}",
        zip_path.display(),
        dest_dir.display()
    );

    let file = File::open(zip_path).map_err(|e| format!("Failed to open zip: {e}"))?;

    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Failed to read zip archive: {e}"))?;

    let total_files = archive.len();
    log::info!("Archive contains {total_files} files");
    if total_files == 0 {
        return Err("The app package zip is empty.".to_string());
    }

    // Create destination directory
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to create install directory: {e}"))?;

    emit_progress(window, "extracting", 0, "Extracting application files...");

    let mut extracted = 0u64;
    let mut last_percent = 0u64;

    for i in 0..total_files {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry {i}: {e}"))?;

        let outpath = match entry.enclosed_name() {
            Some(path) => dest_dir.join(path),
            None => continue, // Skip unsafe paths
        };

        // Skip symlinks to prevent path traversal / arbitrary file writes.
        if entry.is_symlink() {
            log::warn!("Skipping symlink entry: {:?}", entry.name());
            continue;
        }

        if entry.is_dir() {
            std::fs::create_dir_all(&outpath)
                .map_err(|e| format!("Failed to create dir {}: {}", outpath.display(), e))?;
        } else {
            // Create parent directory if needed
            outpath
                .parent()
                .map(|parent| {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("Failed to create parent dir: {e}"))
                })
                .transpose()?;

            let mut outfile = File::create(&outpath)
                .map_err(|e| format!("Failed to create file {}: {}", outpath.display(), e))?;

            // Copy file content
            io::copy(&mut entry, &mut outfile)
                .map_err(|e| format!("Failed to extract {}: {}", outpath.display(), e))?;
        }

        // Preserve Unix permission bits stored in the archive — required for
        // the .app bundle's Contents/MacOS executables on macOS. Zips created
        // on Windows carry no modes, so this is a no-op there.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Some(mode) = entry.unix_mode() {
                let _ = std::fs::set_permissions(
                    &outpath,
                    std::fs::Permissions::from_mode(mode & 0o7777),
                );
            }
        }

        extracted += 1;
        let percent =
            (extracted * 100) / u64::try_from(total_files).expect("zip file count fits in u64");

        // Only emit when percent changes (avoid flooding the event loop)
        if percent != last_percent {
            last_percent = percent;
            emit_progress(
                window,
                "extracting",
                percent,
                &format!("Extracting application files... {percent}%"),
            );
        }
    }

    emit_progress(window, "extracting", 100, "Application files extracted.");
    log::info!("Extraction complete: {extracted} files");

    Ok(())
}

/// Get the path to the bundled app-package.zip.
/// For the offline installer, the zip is embedded via include_bytes! and
/// extracted to a temp file at runtime.
/// For the online installer, the zip is downloaded to a temp file.
///
/// Only compiled when it can actually be called: pure-offline builds use it
/// for real, and test builds exercise it directly. When both `offline` and
/// `online` features are enabled the online path wins and this would be dead
/// code, so it is cfg'd out of non-test builds in that configuration.
#[cfg(any(test, all(feature = "offline", not(feature = "online"))))]
pub(crate) fn get_bundled_zip_path() -> Option<PathBuf> {
    #[cfg(test)]
    {
        if crate::test_support::bundled_zip_missing() {
            return None;
        }
        if let Some(path) = crate::test_support::bundled_zip_override() {
            return Some(path);
        }
    }
    #[cfg(feature = "offline")]
    {
        // The zip is embedded at compile time via include_bytes!.
        // We extract it to a temp file so the zip crate can stream it.
        let temp_zip = std::env::temp_dir().join(format!(
            "android-mcp-app-package-bundled-{}.zip",
            std::process::id()
        ));
        match std::fs::write(&temp_zip, BUNDLED_ZIP) {
            Ok(()) => {
                log::info!("Extracted bundled zip to temp: {}", temp_zip.display());
                Some(temp_zip)
            }
            Err(e) => {
                log::error!("Failed to write bundled zip to temp: {e}");
                None
            }
        }
    }
    #[cfg(not(feature = "offline"))]
    {
        // Online installer — no bundled zip
        None
    }
}

#[cfg(any(test, all(feature = "offline", not(feature = "online"))))]
use std::path::PathBuf;

// Embedded app-package.zip for the offline installer.
// The path is relative to the installer/src-tauri/ directory.
// Also needed by test builds (the function above stays compiled under `test`
// even when `online` shadows the offline path in production code).
#[cfg(all(feature = "offline", any(test, not(feature = "online"))))]
const BUNDLED_ZIP: &[u8] = include_bytes!("../resources/app-package.zip");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{temp_dir, test_lock};
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    /// Builds a zip archive in `dir` with the given entries:
    /// `(name, is_dir, is_symlink, contents)`.
    fn make_zip(path: &Path, entries: &[(&str, bool, bool, &[u8])]) -> PathBuf {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, is_dir, is_symlink, contents) in entries {
            if *is_symlink {
                // add_symlink marks the entry with the Unix symlink mode.
                let target = std::str::from_utf8(contents).unwrap();
                zip.add_symlink(*name, target, options).unwrap();
            } else if *is_dir {
                zip.add_directory(*name, options).unwrap();
            } else {
                zip.start_file(*name, options).unwrap();
                zip.write_all(contents).unwrap();
            }
        }
        zip.finish().unwrap();
        path.to_path_buf()
    }

    fn mock_window() -> (
        tauri::App<tauri::test::MockRuntime>,
        tauri::Window<tauri::test::MockRuntime>,
    ) {
        let app = crate::test_support::mock_app();
        let window = crate::test_support::mock_window(&app);
        (app, window)
    }

    /// Byte offsets of every local-file-header (`PK\x03\x04`) signature.
    fn local_header_positions(bytes: &[u8]) -> Vec<usize> {
        let sig: &[u8] = b"PK\x03\x04";
        bytes
            .windows(4)
            .enumerate()
            .filter_map(|(i, w)| (w == sig).then_some(i))
            .collect()
    }

    /// Smashes entry `index`'s local-file-header signature so
    /// `ZipArchive::by_index` fails on it.
    fn corrupt_local_header(bytes: &mut [u8], index: usize) {
        let pos = local_header_positions(bytes)[index];
        bytes[pos..pos + 4].copy_from_slice(b"JUNK");
    }

    /// Flips a byte inside entry `index`'s compressed payload so the
    /// inflate/CRC check fails while `io::copy` drains the entry.
    fn corrupt_entry_data(bytes: &mut [u8], index: usize) {
        let pos = local_header_positions(bytes)[index];
        // Local header: name length @ +26, extra length @ +28 (u16 LE).
        let name_len = usize::from(u16::from_le_bytes([bytes[pos + 26], bytes[pos + 27]]));
        let extra_len = usize::from(u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]));
        let data_start = pos + 30 + name_len + extra_len;
        bytes[data_start + 2] ^= 0xFF;
    }

    #[test]
    fn extract_zip_fails_for_missing_archive() {
        let _guard = test_lock();
        let dir = temp_dir("extract-missing");
        let (_app, window) = mock_window();
        let err = extract_zip(
            &dir.path().join("nope.zip"),
            &dir.path().join("dest"),
            &window,
        )
        .expect_err("should fail");
        assert!(err.contains("Failed to open zip"), "got: {err}");
    }

    #[test]
    fn extract_zip_fails_for_invalid_archive() {
        let _guard = test_lock();
        let dir = temp_dir("extract-invalid");
        let zip_path = dir.path().join("bad.zip");
        std::fs::write(&zip_path, b"this is not a zip file at all..............").unwrap();
        let (_app, window) = mock_window();
        let err =
            extract_zip(&zip_path, &dir.path().join("dest"), &window).expect_err("should fail");
        assert!(err.contains("Failed to read zip archive"), "got: {err}");
    }

    #[test]
    fn extract_zip_fails_for_empty_archive() {
        let _guard = test_lock();
        let dir = temp_dir("extract-empty");
        let zip_path = dir.path().join("empty.zip");
        let file = File::create(&zip_path).unwrap();
        zip::ZipWriter::new(file).finish().unwrap();
        let (_app, window) = mock_window();
        let err =
            extract_zip(&zip_path, &dir.path().join("dest"), &window).expect_err("should fail");
        assert!(err.contains("empty"), "got: {err}");
    }

    #[test]
    fn extract_zip_extracts_files_and_dirs() {
        let _guard = test_lock();
        let dir = temp_dir("extract-ok");
        let zip_path = dir.path().join("pkg.zip");
        make_zip(
            &zip_path,
            &[
                ("top.txt", false, false, b"hello"),
                ("sub/", true, false, b""),
                ("sub/nested.txt", false, false, b"nested-content"),
            ],
        );
        let dest = dir.path().join("dest");
        let (_app, window) = mock_window();
        extract_zip(&zip_path, &dest, &window).expect("extract should succeed");

        assert_eq!(
            std::fs::read_to_string(dest.join("top.txt")).unwrap(),
            "hello"
        );
        assert_eq!(
            std::fs::read_to_string(dest.join("sub").join("nested.txt")).unwrap(),
            "nested-content"
        );
        assert!(dest.join("sub").is_dir());
    }

    /// Unix mode bits stored in the archive must be applied on extraction —
    /// the .app bundle's Contents/MacOS executables rely on this.
    #[test]
    #[cfg(unix)]
    fn extract_zip_preserves_unix_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let _guard = test_lock();
        let dir = temp_dir("extract-perms");
        let zip_path = dir.path().join("pkg.zip");
        let file = File::create(&zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("tool", options.unix_permissions(0o755))
            .unwrap();
        zip.write_all(b"#!/bin/sh\n").unwrap();
        zip.start_file("data.txt", options.unix_permissions(0o644))
            .unwrap();
        zip.write_all(b"data").unwrap();
        zip.finish().unwrap();

        let dest = dir.path().join("dest");
        let (_app, window) = mock_window();
        extract_zip(&zip_path, &dest, &window).expect("extract should succeed");

        let mode = |name: &str| {
            std::fs::metadata(dest.join(name))
                .unwrap()
                .permissions()
                .mode()
                & 0o777
        };
        assert_eq!(mode("tool"), 0o755);
        assert_eq!(mode("data.txt"), 0o644);
    }

    #[test]
    fn extract_zip_skips_symlinks_and_unsafe_paths() {
        let _guard = test_lock();
        let dir = temp_dir("extract-unsafe");
        let zip_path = dir.path().join("unsafe.zip");
        // Symlink entry + traversal entry + absolute-ish entry.
        make_zip(
            &zip_path,
            &[
                ("link", false, true, b"/etc/passwd"),
                ("../escape.txt", false, false, b"evil"),
                ("ok.txt", false, false, b"fine"),
            ],
        );
        let dest = dir.path().join("dest");
        let (_app, window) = mock_window();
        extract_zip(&zip_path, &dest, &window).expect("extract should succeed");

        assert!(dest.join("ok.txt").exists());
        assert!(!dest.join("link").exists(), "symlink must be skipped");
        // Only ok.txt should have been extracted — nothing escaped `dest`.
        let extracted: Vec<_> = std::fs::read_dir(&dest)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(extracted, [std::ffi::OsString::from("ok.txt")]);
    }

    #[test]
    fn extract_zip_fails_when_dest_blocked() {
        let _guard = test_lock();
        let dir = temp_dir("extract-destblocked");
        let zip_path = dir.path().join("pkg.zip");
        make_zip(&zip_path, &[("a.txt", false, false, b"x")]);
        // Destination path contains a FILE component → create_dir_all fails.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let dest = blocker.join("dest");
        let (_app, window) = mock_window();
        let err = extract_zip(&zip_path, &dest, &window).expect_err("should fail");
        assert!(err.contains("install directory"), "got: {err}");
    }

    #[test]
    fn extract_zip_fails_when_entry_header_is_corrupt() {
        let _guard = test_lock();
        let dir = temp_dir("extract-badhdr");
        let zip_path = dir.path().join("pkg.zip");
        make_zip(
            &zip_path,
            &[
                ("a.txt", false, false, b"aaa"),
                ("b.txt", false, false, b"bbb"),
            ],
        );
        let mut bytes = std::fs::read(&zip_path).unwrap();
        corrupt_local_header(&mut bytes, 1);
        std::fs::write(&zip_path, &bytes).unwrap();

        let (_app, window) = mock_window();
        let err =
            extract_zip(&zip_path, &dir.path().join("dest"), &window).expect_err("should fail");
        assert!(err.contains("zip entry"), "got: {err}");
    }

    /// A directory entry whose path crosses an existing FILE fails in
    /// `create_dir_all`.
    #[test]
    fn extract_zip_fails_when_dir_entry_blocked_by_file() {
        let _guard = test_lock();
        let dir = temp_dir("extract-dirblocked");
        let zip_path = dir.path().join("pkg.zip");
        // "blocker" extracts as a file first; "blocker/sub/" then cannot
        // be created as a directory beneath it.
        make_zip(
            &zip_path,
            &[
                ("blocker", false, false, b"x"),
                ("blocker/sub/", true, false, b""),
            ],
        );
        let (_app, window) = mock_window();
        let err =
            extract_zip(&zip_path, &dir.path().join("dest"), &window).expect_err("should fail");
        assert!(err.contains("Failed to create dir"), "got: {err}");
    }

    /// A file entry whose parent path crosses an existing FILE fails in
    /// the parent `create_dir_all`.
    #[test]
    fn extract_zip_fails_when_parent_dir_blocked_by_file() {
        let _guard = test_lock();
        let dir = temp_dir("extract-parentblocked");
        let zip_path = dir.path().join("pkg.zip");
        make_zip(
            &zip_path,
            &[
                ("f.txt", false, false, b"x"),
                ("f.txt/inner.txt", false, false, b"y"),
            ],
        );
        let (_app, window) = mock_window();
        let err =
            extract_zip(&zip_path, &dir.path().join("dest"), &window).expect_err("should fail");
        assert!(err.contains("Failed to create parent dir"), "got: {err}");
    }

    /// A file entry whose output path already exists as a DIRECTORY fails
    /// in `File::create`.
    #[test]
    fn extract_zip_fails_when_output_path_is_a_directory() {
        let _guard = test_lock();
        let dir = temp_dir("extract-outdir");
        let zip_path = dir.path().join("pkg.zip");
        make_zip(&zip_path, &[("blocked.txt", false, false, b"x")]);
        let dest = dir.path().join("dest");
        std::fs::create_dir_all(dest.join("blocked.txt")).unwrap();

        let (_app, window) = mock_window();
        let err = extract_zip(&zip_path, &dest, &window).expect_err("should fail");
        assert!(err.contains("Failed to create file"), "got: {err}");
    }

    /// Corrupted compressed data fails the inflate/CRC check inside
    /// `io::copy`.
    #[test]
    fn extract_zip_fails_when_entry_data_is_corrupt() {
        let _guard = test_lock();
        let dir = temp_dir("extract-baddata");
        let zip_path = dir.path().join("pkg.zip");
        // Generous payloads keep the flipped byte inside compressed data.
        let payload = vec![b'x'; 200];
        make_zip(
            &zip_path,
            &[
                ("a.bin", false, false, payload.as_slice()),
                ("b.bin", false, false, payload.as_slice()),
            ],
        );
        let mut bytes = std::fs::read(&zip_path).unwrap();
        corrupt_entry_data(&mut bytes, 0);
        std::fs::write(&zip_path, &bytes).unwrap();

        let (_app, window) = mock_window();
        let err =
            extract_zip(&zip_path, &dir.path().join("dest"), &window).expect_err("should fail");
        assert!(err.contains("Failed to extract"), "got: {err}");
    }

    /// With more than 100 entries the first extracted file still reports
    /// 0 %, equal to `last_percent` — the emit branch must be skipped.
    #[test]
    fn extract_zip_skips_emit_when_percent_is_unchanged() {
        let _guard = test_lock();
        let dir = temp_dir("extract-samepct");
        let zip_path = dir.path().join("many.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for i in 0..150 {
                let name = format!("f{i}.txt");
                zip.start_file(name.as_str(), options).unwrap();
                zip.write_all(b"x").unwrap();
            }
            zip.finish().unwrap();
        }
        let dest = dir.path().join("dest");
        let (_app, window) = mock_window();
        extract_zip(&zip_path, &dest, &window).expect("extract should succeed");
        assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 150);
    }

    #[test]
    fn get_bundled_zip_path_uses_override() {
        let _guard = test_lock();
        let dir = temp_dir("extract-zipovr");
        let zip_path = dir.path().join("custom.zip");
        std::fs::write(&zip_path, b"zip").unwrap();
        crate::test_support::set_bundled_zip(Some(zip_path.clone()));
        assert_eq!(get_bundled_zip_path(), Some(zip_path));
        crate::test_support::set_bundled_zip(None);
    }

    #[test]
    fn get_bundled_zip_path_reports_missing() {
        let _guard = test_lock();
        crate::test_support::arm_bundled_zip_missing();
        assert_eq!(get_bundled_zip_path(), None);
        crate::test_support::disarm_bundled_zip_missing();
    }

    #[cfg(feature = "offline")]
    #[test]
    fn get_bundled_zip_path_extracts_embedded_zip() {
        let _guard = test_lock();
        // No overrides → real bundled zip written to temp.
        let path = get_bundled_zip_path().expect("bundled zip should exist");
        assert!(path.exists());
        assert!(path.to_string_lossy().contains("app-package-bundled"));
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(feature = "offline")]
    #[test]
    fn get_bundled_zip_path_returns_none_when_temp_write_fails() {
        let _guard = test_lock();
        // The temp path is deterministic per process — pre-create it as a
        // directory so fs::write fails and the function returns None.
        let temp_zip = std::env::temp_dir().join(format!(
            "android-mcp-app-package-bundled-{}.zip",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&temp_zip);
        std::fs::create_dir_all(&temp_zip).unwrap();

        assert_eq!(get_bundled_zip_path(), None);

        std::fs::remove_dir_all(&temp_zip).unwrap();
    }
}
