//! Runtime assets downloaded on first use and cached under
//! `~/.android-mcp-server/` (scrcpy server jar, UiAutomator2 server APKs).

use std::path::{Path, PathBuf};

/// Root directory for downloaded runtime assets: `~/.android-mcp-server/`.
pub fn data_dir() -> PathBuf {
    home_dir().join(".android-mcp-server")
}

fn home_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home);
    }
    if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(userprofile);
    }
    PathBuf::from(".")
}

/// SHA-256 of `bytes` as a lowercase hex string.
fn sha256_hex_bytes(bytes: &[u8]) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// SHA-256 of `path` as a lowercase hex string.
fn sha256_hex(path: &Path) -> Result<String, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    Ok(sha256_hex_bytes(&bytes))
}

/// Whether `path` exists and — when `expected` is set — matches the given
/// lowercase SHA-256 hex digest.
fn file_matches(path: &Path, expected: Option<&str>) -> bool {
    if !path.exists() {
        return false;
    }
    expected.is_none_or(|expected| {
        sha256_hex(path).is_ok_and(|hash| hash.eq_ignore_ascii_case(expected))
    })
}

// `#[cfg(test)]` one-shot flag: the next [`http_client`] call on this thread
// reports a build failure so the `?` error arm in [`download_cached`] is
// reachable — `Client::builder().build()` essentially never fails with this
// fixed config, so the real error path cannot be exercised without injection.
// Thread-local because `download_cached` runs synchronously and the suite runs
// tests in parallel — a process-global flag could be consumed by an unrelated
// concurrent download.
#[cfg(test)]
thread_local! {
    static FAIL_HTTP_CLIENT_BUILD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Build the blocking HTTP client used for downloads.
///
/// Statement-level `cfg` keeps a single function in both builds — a
/// `#[cfg(not(test))]` twin would be uncoverable under `--lib` coverage.
/// `Client::builder().build()` cannot be made to fail in tests, so the error
/// mapping is a named fn (directly unit-tested) rather than an inline
/// `map_err` closure that coverage can never execute.
fn http_client_build_err(e: impl std::fmt::Display) -> String {
    format!("Failed to create HTTP client: {e}")
}

fn http_client() -> Result<reqwest::blocking::Client, String> {
    #[cfg(test)]
    if FAIL_HTTP_CLIENT_BUILD.with(|flag| flag.replace(false)) {
        return Err("Failed to create HTTP client: injected test failure".to_string());
    }
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(http_client_build_err)
}

/// Download `url` to `dest` unless it is already cached.
///
/// The body is written to a PID-suffixed temp file and renamed into place,
/// so concurrent processes never observe a partial file; if another process
/// wins the race, its copy is reused.
///
/// `expected_sha256` (lowercase hex, as published next to the release
/// asset) is verified against the cached copy and against every fresh
/// download: a corrupt cached copy is re-downloaded once, and a checksum
/// mismatch after download is an error.
///
/// # Errors
///
/// Returns an error if the HTTP request fails, the response status is not
/// successful, the response body cannot be read, any file I/O fails, or the
/// downloaded file's SHA-256 does not match `expected_sha256`.
pub fn download_cached(
    dest: &Path,
    url: &str,
    expected_sha256: Option<&str>,
) -> Result<(), String> {
    if file_matches(dest, expected_sha256) {
        return Ok(());
    }
    if dest.exists() {
        // Present but failed the checksum — drop the corrupt copy before
        // re-downloading.
        log::warn!(
            "Cached {} failed checksum verification — re-downloading",
            dest.display()
        );
        let _ = std::fs::remove_file(dest);
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    }
    log::info!("Downloading {url} ...");
    let mut tmp_name = dest.as_os_str().to_owned();
    tmp_name.push(format!(".download.{}", std::process::id()));
    let tmp = PathBuf::from(tmp_name);

    let result = (|| -> Result<(), String> {
        let client = http_client()?;
        let response = client
            .get(url)
            .send()
            .map_err(|e| format!("HTTP request failed: {e}"))?;
        if !response.status().is_success() {
            return Err(format!("Download failed: HTTP {}", response.status()));
        }
        let bytes = response
            .bytes()
            .map_err(|e| format!("Failed to read response body: {e}"))?;
        std::fs::write(&tmp, &bytes)
            .map_err(|e| format!("Failed to write {}: {e}", tmp.display()))?;
        if expected_sha256.is_some() && !file_matches(&tmp, expected_sha256) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Checksum mismatch for {url}"));
        }
        std::fs::rename(&tmp, dest).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Failed to rename temp file: {e}")
        })
    })();

    match result {
        Ok(()) => {
            log::info!("Cached {}", dest.display());
            Ok(())
        }
        Err(_) if file_matches(dest, expected_sha256) => {
            log::info!("{} cached by concurrent process", dest.display());
            Ok(())
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::EnvGuard;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    /// SHA-256 of the ASCII bytes `abc` (known-answer test).
    const SHA256_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    /// Start a one-shot HTTP/1.1 server on an ephemeral port. It accepts a
    /// single connection, drains the request head, waits `delay`, then
    /// replies with `status` + `body` and closes. Returns the URL to GET.
    fn one_shot_server(status: &'static str, body: &'static [u8], delay: Duration) -> String {
        one_shot_server_opts(status, body, delay, false)
    }

    /// [`one_shot_server`] variant; `nonblocking` makes `accept()` fail
    /// immediately when no client is pending (covers the early-return arm).
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "test-only helper; a single flag is clearer than an enum here"
    )]
    fn one_shot_server_opts(
        status: &'static str,
        body: &'static [u8],
        delay: Duration,
        nonblocking: bool,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
        if nonblocking {
            listener.set_nonblocking(true).expect("set nonblocking");
        }
        let addr = listener.local_addr().expect("local addr");
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            // Drain the request head (headers end with \r\n\r\n).
            let mut buf = Vec::with_capacity(2048);
            let mut chunk = [0u8; 2048];
            while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 8192 {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => return,
                    Ok(n) => buf.extend_from_slice(&chunk[..n]),
                }
            }
            std::thread::sleep(delay);
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body);
            let _ = stream.flush();
        });
        format!("http://{addr}/asset.bin")
    }

    #[test]
    fn data_dir_and_home_dir_env_fallbacks() {
        let mut env = EnvGuard::new();
        let tmp = tempfile::tempdir().expect("tempdir");
        let home = tmp.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let home_str = home.to_str().unwrap().to_string();

        // HOME wins over USERPROFILE.
        env.set("HOME", &home_str);
        env.set(
            "USERPROFILE",
            &tmp.path().join("profile").display().to_string(),
        );
        assert_eq!(data_dir(), home.join(".android-mcp-server"));
        assert_eq!(home_dir(), home);

        // USERPROFILE is the fallback when HOME is absent.
        env.remove("HOME");
        let profile = tmp.path().join("profile");
        std::fs::create_dir_all(&profile).unwrap();
        env.set("USERPROFILE", &profile.display().to_string());
        assert_eq!(home_dir(), profile);
        assert_eq!(data_dir(), profile.join(".android-mcp-server"));

        // Neither set → current directory.
        env.remove("HOME");
        env.remove("USERPROFILE");
        assert_eq!(home_dir(), PathBuf::from("."));
        assert_eq!(data_dir(), PathBuf::from(".").join(".android-mcp-server"));
        // Restore real env vars only after the env-dependent asserts above.
        drop(env);
    }

    #[test]
    fn sha256_hex_known_answer_and_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("abc.bin");
        std::fs::write(&file, b"abc").unwrap();
        assert_eq!(sha256_hex(&file).unwrap(), SHA256_ABC);

        let missing = dir.path().join("nope.bin");
        let err = sha256_hex(&missing).unwrap_err();
        assert!(err.contains("Failed to read"));
    }

    #[test]
    fn file_matches_presence_and_checksum() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("asset.bin");

        // Missing file → false regardless of expectation.
        assert!(!file_matches(&file, None));
        assert!(!file_matches(&file, Some(SHA256_ABC)));

        std::fs::write(&file, b"abc").unwrap();
        // Exists + no expectation → true.
        assert!(file_matches(&file, None));
        // Correct checksum (also uppercase → case-insensitive compare).
        assert!(file_matches(&file, Some(SHA256_ABC)));
        assert!(file_matches(&file, Some(&SHA256_ABC.to_uppercase())));
        // Wrong checksum → false.
        assert!(!file_matches(&file, Some(&"0".repeat(64))));
    }

    #[test]
    fn download_cached_returns_early_on_valid_cache() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("cached.bin");
        std::fs::write(&dest, b"abc").unwrap();
        // Bogus URL proves no HTTP request is attempted.
        download_cached(&dest, "http://127.0.0.1:1/unreachable", Some(SHA256_ABC))
            .expect("cached file must be accepted");
        assert_eq!(std::fs::read(&dest).unwrap(), b"abc");
    }

    #[test]
    fn download_cached_replaces_corrupt_cache_and_creates_parents() {
        let dir = tempfile::tempdir().unwrap();
        // Nested destination whose parents do not exist yet.
        let dest = dir.path().join("deep").join("nested").join("asset.bin");
        // Corrupt pre-existing cache at a *different* path is not needed —
        // the missing-parents case covers create_dir_all. For the corrupt
        // path, pre-seed the real dest's parent with garbage first.
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(&dest, b"garbage-not-the-real-bytes").unwrap();

        let body: &[u8] = b"fresh-download-body";
        let url = one_shot_server("200 OK", body, Duration::ZERO);
        // Expected hash of the *served* body.
        let expected = sha256_hex_bytes(body);
        download_cached(&dest, &url, Some(&expected)).expect("download");
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        // Temp file must be gone after rename.
        let tmp = dest.with_file_name(format!("asset.bin.download.{}", std::process::id()));
        assert!(!tmp.exists());
    }

    #[test]
    fn download_cached_surfaces_http_error_status() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("missing.bin");
        let url = one_shot_server("404 Not Found", b"nope", Duration::ZERO);
        let err = download_cached(&dest, &url, None).unwrap_err();
        assert!(err.contains("Download failed: HTTP 404"), "err: {err}");
        assert!(!dest.exists());
    }

    #[test]
    fn download_cached_surfaces_connection_failure() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("x.bin");
        // Port 1 is privileged/unused → connection refused.
        let err = download_cached(&dest, "http://127.0.0.1:1/x", None).unwrap_err();
        assert!(err.contains("HTTP request failed"), "err: {err}");
    }

    #[test]
    fn download_cached_rejects_checksum_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("sum.bin");
        let url = one_shot_server("200 OK", b"actual-body", Duration::ZERO);
        // Hash of different content → mismatch.
        let expected = sha256_hex_bytes(b"other-body");
        let err = download_cached(&dest, &url, Some(&expected)).unwrap_err();
        assert!(err.contains("Checksum mismatch"), "err: {err}");
        assert!(!dest.exists());
        // Temp file cleaned up on mismatch.
        let tmp = dest.with_file_name(format!("sum.bin.download.{}", std::process::id()));
        assert!(!tmp.exists());
    }

    #[test]
    fn download_cached_fails_when_destination_is_a_directory() {
        let dir = tempfile::tempdir().unwrap();
        // `dest` exists as a directory → file_matches fails the checksum
        // (sha256_hex cannot read a directory) → download proceeds →
        // rename(tmp, dir) fails on every platform; also exercises
        // remove_file-on-dir being ignored.
        let dest = dir.path().join("as_dir");
        std::fs::create_dir_all(&dest).unwrap();
        let body: &[u8] = b"body";
        let url = one_shot_server("200 OK", body, Duration::ZERO);
        // Expected hash of the *served* body so the tmp checksum passes and
        // the failure surfaces at the rename step.
        let expected = sha256_hex_bytes(body);
        let err = download_cached(&dest, &url, Some(&expected)).unwrap_err();
        assert!(err.contains("Failed to rename temp file"), "err: {err}");
        assert!(dest.is_dir());
    }

    #[test]
    fn download_cached_accepts_concurrent_process_cache() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("raced.bin");
        let body: &[u8] = b"winner-bytes";
        let expected = sha256_hex_bytes(body);

        // "Another process" writes the destination while our request is in
        // flight; the server then answers 500 so `result` is Err — the
        // post-error `file_matches` check must observe the new file.
        let winner = dest.clone();
        let winner_body = body.to_vec();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            let _ = std::fs::write(&winner, &winner_body);
        });

        // Server holds the response for 600 ms — well past the 100 ms write.
        let url = one_shot_server("500 Internal Server Error", b"", Duration::from_millis(600));
        let outcome = download_cached(&dest, &url, Some(&expected));
        writer.join().expect("writer thread");
        outcome.expect("concurrent cache write must be accepted");
        assert_eq!(std::fs::read(&dest).unwrap(), body);
    }

    #[test]
    fn download_cached_fails_when_parent_dir_cannot_be_created() {
        let dir = tempfile::tempdir().unwrap();
        // A regular file blocks the parent path → `create_dir_all` fails
        // before any HTTP request is attempted.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let dest = blocker.join("sub").join("asset.bin");
        let err = download_cached(&dest, "http://127.0.0.1:1/x", None).unwrap_err();
        assert!(err.contains("Failed to create"), "err: {err}");
    }

    #[test]
    fn download_cached_parentless_dest_skips_dir_creation() {
        // `Path::new("").parent()` is `None` → the `if let Some(dir)` guard
        // takes its false edge and `create_dir_all` is skipped entirely; the
        // download then fails on the dead URL as usual.
        let err = download_cached(Path::new(""), "http://127.0.0.1:1/x", None).unwrap_err();
        assert!(err.contains("HTTP"), "err: {err}");
    }

    /// One-shot server that declares `content_length` in the response head
    /// but writes only `body` before closing — `response.bytes()` hits an
    /// unexpected EOF and returns an error. `nonblocking` makes `accept()`
    /// fail immediately when no client is pending (covers the early-return
    /// arm, same as [`one_shot_server_opts`]).
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "test-only helper; a single flag is clearer than an enum here"
    )]
    fn truncated_body_server(
        content_length: usize,
        body: &'static [u8],
        nonblocking: bool,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
        if nonblocking {
            listener.set_nonblocking(true).expect("set nonblocking");
        }
        let addr = listener.local_addr().expect("local addr");
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut buf = Vec::with_capacity(2048);
            let mut chunk = [0u8; 2048];
            while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 8192 {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => return,
                    Ok(n) => buf.extend_from_slice(&chunk[..n]),
                }
            }
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {content_length}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body);
            let _ = stream.flush();
        });
        format!("http://{addr}/asset.bin")
    }

    #[test]
    fn download_cached_surfaces_body_read_failure() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("trunc.bin");
        // Promised 1 KiB, delivers 3 bytes then closes → bytes() errors.
        let url = truncated_body_server(1024, b"abc", false);
        let err = download_cached(&dest, &url, None).unwrap_err();
        assert!(err.contains("Failed to read response body"), "err: {err}");
        assert!(!dest.exists());
    }

    #[test]
    fn download_cached_surfaces_temp_write_failure() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("w.bin");
        // Pre-create a *directory* at the temp path → `fs::write` fails.
        let mut tmp_name = dest.as_os_str().to_owned();
        tmp_name.push(format!(".download.{}", std::process::id()));
        let tmp = PathBuf::from(tmp_name);
        std::fs::create_dir_all(&tmp).unwrap();
        let url = one_shot_server("200 OK", b"body", Duration::ZERO);
        let err = download_cached(&dest, &url, None).unwrap_err();
        assert!(err.contains("Failed to write"), "err: {err}");
        assert!(!dest.exists());
    }

    #[test]
    fn one_shot_server_early_return_paths() {
        // Nonblocking listener with no pending client → `accept()` fails
        // immediately → the server thread returns early.
        let _url = one_shot_server_opts("200 OK", b"x", Duration::ZERO, true);
        std::thread::sleep(Duration::from_millis(50));

        // Client connects then closes without sending → the header-drain
        // `read` returns `Ok(0)` → early return.
        let url = one_shot_server("200 OK", b"x", Duration::ZERO);
        let addr = url
            .strip_prefix("http://")
            .and_then(|s| s.strip_suffix("/asset.bin"))
            .expect("server url shape");
        let stream = std::net::TcpStream::connect(addr).expect("connect");
        drop(stream);
        std::thread::sleep(Duration::from_millis(100));

        // `truncated_body_server` shares the same accept/drain early-return
        // arms: nonblocking accept failure, then a connect-and-close that
        // makes the header-drain `read` return `Ok(0)`.
        let _t = truncated_body_server(8, b"x", true);
        std::thread::sleep(Duration::from_millis(50));
        let turl = truncated_body_server(8, b"x", false);
        let taddr = turl
            .strip_prefix("http://")
            .and_then(|s| s.strip_suffix("/asset.bin"))
            .expect("server url shape");
        let tstream = std::net::TcpStream::connect(taddr).expect("connect");
        drop(tstream);
        std::thread::sleep(Duration::from_millis(100));
    }

    #[test]
    fn download_cached_surfaces_http_client_build_failure() {
        // `Client::builder().build()` cannot be made to fail naturally, so the
        // test flag makes `http_client` report the error and covers the `?`
        // arm in `download_cached`.
        FAIL_HTTP_CLIENT_BUILD.with(|flag| flag.set(true));
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("client.bin");
        let err = download_cached(&dest, "http://127.0.0.1:1/x", None).unwrap_err();
        assert!(err.contains("Failed to create HTTP client"), "err: {err}");
        assert!(!dest.exists());
    }

    #[test]
    fn http_client_build_error_message_format() {
        // `Client::builder().build()` cannot be made to fail naturally, so the
        // `map_err` target is exercised directly with any `Display` value.
        assert_eq!(
            http_client_build_err("boom"),
            "Failed to create HTTP client: boom"
        );
    }
}
