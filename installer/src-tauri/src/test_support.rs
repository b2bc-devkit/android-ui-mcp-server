//! Shared helpers and `#[cfg(test)]`-only override hooks for unit tests.
//!
//! Production code consults the accessors in this module only in test
//! builds; every accessor returns the real behaviour unless a test has
//! installed an override. Tests that touch overrides or process-wide
//! state (environment variables, the shared HKCU test registry key,
//! fixed-name files in the temp dir) must hold [`TEST_LOCK`] for their
//! whole duration so parallel tests cannot observe each other's
//! overrides.

// Each seam is consumed only by the platform-gated tests that need it —
// on any given OS a subset of these helpers is unused.
#![allow(
    dead_code,
    reason = "test seams are consumed only by platform-gated tests; each platform uses a subset"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::detect::ExistingInstall;
use crate::install::InstallState;

/// Serializes tests that mutate process-wide state: environment variables,
/// the shared HKCU test registry key, fixed-name temp files, and the
/// override statics below.
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());

fn mutex_lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Locks [`TEST_LOCK`], tolerating poisoning from a previously panicked test.
pub(crate) fn test_lock() -> MutexGuard<'static, ()> {
    init_test_logging();
    mutex_lock(&TEST_LOCK)
}

// ---------- logging ----------

struct NoopLogger;

impl log::Log for NoopLogger {
    fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
        true
    }
    fn log(&self, _record: &log::Record<'_>) {}
    fn flush(&self) {}
}

static NOOP_LOGGER: NoopLogger = NoopLogger;
static INIT_LOG: std::sync::Once = std::sync::Once::new();

/// Installs a no-op logger at `Trace` level so `log::*` macro arguments are
/// actually evaluated during tests. Without this, `log::max_level()` is
/// `Off` and the argument expressions of multi-line `log::` calls never
/// run — leaving phantom uncovered lines in coverage reports.
pub(crate) fn init_test_logging() {
    INIT_LOG.call_once(|| {
        let _ = log::set_logger(&NOOP_LOGGER);
        log::set_max_level(log::LevelFilter::Trace);
    });
}

// ---------- environment ----------

/// Sets a process environment variable.
///
/// Callers must hold [`test_lock`] — env mutation is process-global and
/// Rust 2024 marks `set_var`/`remove_var` unsafe for that reason.
pub(crate) fn set_env(key: &str, value: impl AsRef<std::ffi::OsStr>) {
    // SAFETY: all callers serialize env mutation through TEST_LOCK.
    unsafe { std::env::set_var(key, value) };
}

/// Removes a process environment variable. Same contract as [`set_env`].
pub(crate) fn remove_env(key: &str) {
    // SAFETY: all callers serialize env mutation through TEST_LOCK.
    unsafe { std::env::remove_var(key) };
}

/// RAII guard that sets or removes an env var and restores the previous
/// value on drop — panic-safe. Requires the caller to hold [`test_lock`].
pub(crate) struct EnvVar {
    key: &'static str,
    saved: Option<std::ffi::OsString>,
}

impl EnvVar {
    /// Sets `key` to `value`, restoring the old value on drop.
    pub(crate) fn set(key: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
        let saved = std::env::var_os(key);
        set_env(key, value);
        Self { key, saved }
    }

    /// Removes `key`, restoring the old value on drop.
    pub(crate) fn unset(key: &'static str) -> Self {
        let saved = std::env::var_os(key);
        remove_env(key);
        Self { key, saved }
    }
}

impl Drop for EnvVar {
    fn drop(&mut self) {
        match &self.saved {
            Some(value) => set_env(self.key, value),
            None => remove_env(self.key),
        }
    }
}

// ---------- temp dirs ----------

/// Creates a unique temporary directory that is removed on drop.
pub(crate) fn temp_dir(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("android-mcp-test-{tag}-"))
        .tempdir()
        .expect("failed to create test temp dir")
}

// ---------- mock tauri app ----------

/// Builds a mock Tauri app with the installer state managed.
pub(crate) fn mock_app() -> tauri::App<tauri::test::MockRuntime> {
    tauri::test::mock_builder()
        .manage(Arc::new(Mutex::new(InstallState::default())))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("failed to build mock app")
}

/// Builds a `"main"` window on `app` and returns its `Window`.
pub(crate) fn mock_window(
    app: &tauri::App<tauri::test::MockRuntime>,
) -> tauri::Window<tauri::test::MockRuntime> {
    let webview_window =
        tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
            .build()
            .expect("failed to build mock window");
    let webview: &tauri::Webview<tauri::test::MockRuntime> = webview_window.as_ref();
    webview.window()
}

// ---------- detect.rs overrides ----------

static TEST_EXISTING: Mutex<Option<Vec<ExistingInstall>>> = Mutex::new(None);

/// The test-installed existing-install list, if any.
pub(crate) fn existing_installations_override() -> Option<Vec<ExistingInstall>> {
    mutex_lock(&TEST_EXISTING).clone()
}

/// Installs (`Some`) or clears (`None`) the existing-install override.
pub(crate) fn set_existing_installations(installs: Option<Vec<ExistingInstall>>) {
    *mutex_lock(&TEST_EXISTING) = installs;
}

static TEST_ENUM_FAIL: AtomicBool = AtomicBool::new(false);
static TEST_ENUM_NEEDED: AtomicU32 = AtomicU32::new(0);
static RM_FAIL_STAGE: AtomicU8 = AtomicU8::new(0);

/// Arms a one-shot `EnumProcesses` failure for `kill_processes_under`.
pub(crate) fn arm_enum_processes_failure() {
    TEST_ENUM_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed `EnumProcesses` failure; returns `true` once.
pub(crate) fn take_enum_processes_failure() -> bool {
    TEST_ENUM_FAIL.swap(false, Ordering::Relaxed)
}

/// Overrides the `needed` byte count reported by `EnumProcesses`.
/// `0` means "use the real value".
pub(crate) fn set_enum_processes_needed(needed_bytes: u32) {
    TEST_ENUM_NEEDED.store(needed_bytes, Ordering::Relaxed);
}

/// Returns the overridden `needed` count, or `real` when not overridden.
pub(crate) fn enum_processes_needed(real: u32) -> u32 {
    let override_ = TEST_ENUM_NEEDED.load(Ordering::Relaxed);
    if override_ == 0 { real } else { override_ }
}

static TEST_IMAGE_NAME_FAIL: AtomicBool = AtomicBool::new(false);

/// Arms a one-shot `QueryFullProcessImageNameW` failure for
/// `kill_processes_under` — simulates the real-world race where a process
/// exits between `OpenProcess` and the image-name query.
pub(crate) fn arm_image_name_failure() {
    TEST_IMAGE_NAME_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed image-name failure; returns `true` once.
pub(crate) fn take_image_name_failure() -> bool {
    TEST_IMAGE_NAME_FAIL.swap(false, Ordering::Relaxed)
}

/// Arms a Restart Manager failure at `stage` (1 = RmStartSession,
/// 2 = RmRegisterResources, 3 = second RmGetList).
pub(crate) fn arm_rm_fail(stage: u8) {
    RM_FAIL_STAGE.store(stage, Ordering::Relaxed);
}

/// Disarms the Restart Manager failure injection.
pub(crate) fn disarm_rm_fail() {
    RM_FAIL_STAGE.store(0, Ordering::Relaxed);
}

/// Returns `true` while `stage` is armed — checked next to each real
/// Restart Manager call so the production error branch stays reachable.
pub(crate) fn rm_should_fail(stage: u8) -> bool {
    RM_FAIL_STAGE.load(Ordering::Relaxed) == stage
}

// ---------- privilege.rs overrides ----------

/// `0` = use the real `IsUserAnAdmin`, `1` = force elevated, `2` = force not.
static TEST_ELEVATED: AtomicU8 = AtomicU8::new(0);

/// Installs an `is_elevated` override for tests.
pub(crate) fn set_elevated_override(value: Option<bool>) {
    TEST_ELEVATED.store(
        match value {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        },
        Ordering::Relaxed,
    );
}

/// The `is_elevated` override, if one is installed.
pub(crate) fn elevated_override() -> Option<bool> {
    match TEST_ELEVATED.load(Ordering::Relaxed) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// `usize::MAX` (> 32) means ShellExecuteW "success" — the default so tests
/// that do not arm a failure exercise the success path.
static TEST_RUNAS_RESULT: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Stubs the `ShellExecuteW("runas", ...)` return value.
pub(crate) fn set_runas_result(result: usize) {
    TEST_RUNAS_RESULT.store(result, Ordering::Relaxed);
}

/// The stubbed `ShellExecuteW` return value.
pub(crate) fn runas_result() -> usize {
    TEST_RUNAS_RESULT.load(Ordering::Relaxed)
}

// ---------- shortcuts.rs overrides ----------

/// `(desktop_dir, start_menu_dir)` roots used instead of the real
/// per-user/per-machine locations. `None` = real behaviour.
static TEST_SHORTCUT_DIRS: Mutex<Option<(PathBuf, PathBuf)>> = Mutex::new(None);

/// The shortcut-directory override, if installed.
pub(crate) fn shortcut_dirs() -> Option<(PathBuf, PathBuf)> {
    mutex_lock(&TEST_SHORTCUT_DIRS).clone()
}

/// Installs (`Some`) or clears (`None`) the shortcut-directory override.
pub(crate) fn set_shortcut_dirs(dirs: Option<(PathBuf, PathBuf)>) {
    *mutex_lock(&TEST_SHORTCUT_DIRS) = dirs;
}

// ---------- adb.rs overrides ----------

static TEST_ADB_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static TEST_ADB_URL: Mutex<Option<String>> = Mutex::new(None);

/// The ADB install-directory override, if installed.
pub(crate) fn adb_dir_override() -> Option<PathBuf> {
    mutex_lock(&TEST_ADB_DIR).clone()
}

/// Installs (`Some`) or clears (`None`) the ADB install-directory override.
pub(crate) fn set_adb_dir(dir: Option<PathBuf>) {
    *mutex_lock(&TEST_ADB_DIR) = dir;
}

/// The ADB download-URL override, if installed.
pub(crate) fn adb_url_override() -> Option<String> {
    mutex_lock(&TEST_ADB_URL).clone()
}

/// Installs (`Some`) or clears (`None`) the ADB download-URL override.
pub(crate) fn set_adb_url(url: Option<String>) {
    *mutex_lock(&TEST_ADB_URL) = url;
}

/// How `adb::detect_package_manager` should behave under test.
#[derive(Clone)]
pub(crate) enum AdbPmOverride {
    /// Pretend no package manager exists — forces the download fallback.
    Disabled,
    /// Run `argv[0]` with `argv[1..]` as the "package manager".
    Command { name: String, argv: Vec<String> },
}

static TEST_ADB_PM: Mutex<Option<AdbPmOverride>> = Mutex::new(None);

/// Forced result for `adb::find_adb` under test.
#[derive(Clone)]
pub(crate) enum AdbPathOverride {
    /// `find_adb` reports "not found".
    NotFound,
    /// `find_adb` reports the given binary path.
    Found(PathBuf),
}

static TEST_ADB_PATH: Mutex<Option<AdbPathOverride>> = Mutex::new(None);

/// The `find_adb` override, if installed.
pub(crate) fn adb_path_override() -> Option<AdbPathOverride> {
    mutex_lock(&TEST_ADB_PATH).clone()
}

/// Installs (`Some`) or clears (`None`) the `find_adb` override.
pub(crate) fn set_adb_path(path: Option<AdbPathOverride>) {
    *mutex_lock(&TEST_ADB_PATH) = path;
}

/// The package-manager override, if installed.
pub(crate) fn adb_pm_override() -> Option<AdbPmOverride> {
    mutex_lock(&TEST_ADB_PM).clone()
}

/// Installs (`Some`) or clears (`None`) the package-manager override.
pub(crate) fn set_adb_pm_override(over: Option<AdbPmOverride>) {
    *mutex_lock(&TEST_ADB_PM) = over;
}

// ---------- extract.rs overrides ----------

static TEST_BUNDLED_ZIP: Mutex<Option<PathBuf>> = Mutex::new(None);
static TEST_BUNDLED_ZIP_MISSING: AtomicBool = AtomicBool::new(false);

/// The bundled-zip path override, if installed.
pub(crate) fn bundled_zip_override() -> Option<PathBuf> {
    mutex_lock(&TEST_BUNDLED_ZIP).clone()
}

/// Installs (`Some`) or clears (`None`) the bundled-zip path override.
pub(crate) fn set_bundled_zip(path: Option<PathBuf>) {
    *mutex_lock(&TEST_BUNDLED_ZIP) = path;
}

/// Arms the "bundled zip missing" override for tests.
pub(crate) fn arm_bundled_zip_missing() {
    TEST_BUNDLED_ZIP_MISSING.store(true, Ordering::Relaxed);
}

/// Clears the "bundled zip missing" override.
pub(crate) fn disarm_bundled_zip_missing() {
    TEST_BUNDLED_ZIP_MISSING.store(false, Ordering::Relaxed);
}

/// Whether the bundled zip should report as missing.
pub(crate) fn bundled_zip_missing() -> bool {
    TEST_BUNDLED_ZIP_MISSING.load(Ordering::Relaxed)
}

// ---------- download.rs override (online feature only) ----------

#[cfg(feature = "online")]
static TEST_DOWNLOAD_URL: Mutex<Option<String>> = Mutex::new(None);

/// The app-package download-URL override (online builds only).
#[cfg(feature = "online")]
pub(crate) fn download_url_override() -> Option<String> {
    mutex_lock(&TEST_DOWNLOAD_URL).clone()
}

/// Installs (`Some`) or clears (`None`) the download-URL override.
#[cfg(feature = "online")]
pub(crate) fn set_download_url(url: Option<String>) {
    *mutex_lock(&TEST_DOWNLOAD_URL) = url;
}

/// A forced SHA256 expectation for tests (online builds only).
#[cfg(feature = "online")]
#[derive(Clone, Copy)]
pub(crate) enum Sha256Override {
    /// Behave as if `EXPECTED_SHA256` were unset — verification is skipped.
    Disabled,
    /// Require this exact hash.
    Hash(&'static str),
}

/// Tri-state override for the expected SHA256: outer `None` = use the
/// compile-time `EXPECTED_SHA256`, `Some(..)` = forced expectation.
#[cfg(feature = "online")]
static TEST_SHA256: Mutex<Option<Sha256Override>> = Mutex::new(None);

/// The expected-SHA256 override (online builds only).
#[cfg(feature = "online")]
pub(crate) fn expected_sha256_override() -> Option<Sha256Override> {
    *mutex_lock(&TEST_SHA256)
}

/// Installs an expected-SHA256 override for tests (online builds only).
/// Pass `None` to clear the override and fall back to the compile-time value.
#[cfg(feature = "online")]
pub(crate) fn set_expected_sha256(value: Option<Sha256Override>) {
    *mutex_lock(&TEST_SHA256) = value;
}

#[cfg(feature = "online")]
static TEST_DOWNLOAD_NOOP: AtomicBool = AtomicBool::new(false);

/// Arms a "successful download that wrote nothing" — `download_app_package`
/// returns `Ok` without creating `dest`, letting callers' missing-package
/// checks run (online builds only).
#[cfg(feature = "online")]
pub(crate) fn arm_download_noop() {
    TEST_DOWNLOAD_NOOP.store(true, Ordering::Relaxed);
}

/// Clears the download-noop override (online builds only).
#[cfg(feature = "online")]
pub(crate) fn disarm_download_noop() {
    TEST_DOWNLOAD_NOOP.store(false, Ordering::Relaxed);
}

/// Whether the next `download_app_package` call should no-op. One-shot:
/// consuming the flag clears it so a stray arm cannot leak into later tests.
#[cfg(feature = "online")]
pub(crate) fn take_download_noop() -> bool {
    TEST_DOWNLOAD_NOOP.swap(false, Ordering::Relaxed)
}

// ---------- setup_runner.rs override ----------

static TEST_SERIALIZE_FAIL: AtomicBool = AtomicBool::new(false);

/// Arms the serialize-failure override — `write_config_string` fails.
pub(crate) fn arm_serialize_fail() {
    TEST_SERIALIZE_FAIL.store(true, Ordering::Relaxed);
}

/// Clears the serialize-failure override.
pub(crate) fn disarm_serialize_fail() {
    TEST_SERIALIZE_FAIL.store(false, Ordering::Relaxed);
}

/// Whether config serialization should fail.
pub(crate) fn serialize_should_fail() -> bool {
    TEST_SERIALIZE_FAIL.load(Ordering::Relaxed)
}

// ---------- privilege.rs failure injection ----------

static TEST_CURRENT_EXE_FAIL: AtomicBool = AtomicBool::new(false);
static TEST_CURRENT_EXE_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
static TEST_RESUME_TS_FAIL: AtomicBool = AtomicBool::new(false);
static TEST_RESUME_SER_FAIL: AtomicBool = AtomicBool::new(false);
static TEST_SPAWN_FAIL: AtomicBool = AtomicBool::new(false);

/// Arms a one-shot `std::env::current_exe` failure — shared by every module
/// that resolves the running executable path.
pub(crate) fn arm_current_exe_failure() {
    TEST_CURRENT_EXE_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed `current_exe` failure; returns `true` once.
pub(crate) fn take_current_exe_failure() -> bool {
    TEST_CURRENT_EXE_FAIL.swap(false, Ordering::Relaxed)
}

/// Overrides the resolved `current_exe` path (`Some`) or clears the
/// override (`None`). Lets tests simulate exe locations a real test binary
/// can never occupy — e.g. a filesystem root whose `parent()` is `None`.
pub(crate) fn set_current_exe_path(path: Option<PathBuf>) {
    *mutex_lock(&TEST_CURRENT_EXE_PATH) = path;
}

/// The `current_exe` path override, if installed.
pub(crate) fn current_exe_path_override() -> Option<PathBuf> {
    mutex_lock(&TEST_CURRENT_EXE_PATH).clone()
}

/// Arms a one-shot process-spawn failure.
pub(crate) fn arm_spawn_failure() {
    TEST_SPAWN_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed spawn failure; returns `true` once.
pub(crate) fn take_spawn_failure() -> bool {
    TEST_SPAWN_FAIL.swap(false, Ordering::Relaxed)
}

static TEST_HTTP_CLIENT_FAIL: AtomicBool = AtomicBool::new(false);
static TEST_ZIP_WRITE_FAIL: AtomicBool = AtomicBool::new(false);

/// Arms a one-shot HTTP-client construction failure (`adb.rs`).
pub(crate) fn arm_http_client_fail() {
    TEST_HTTP_CLIENT_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed HTTP-client failure; returns `true` once.
pub(crate) fn take_http_client_fail() -> bool {
    TEST_HTTP_CLIENT_FAIL.swap(false, Ordering::Relaxed)
}

/// Arms a one-shot zip-download write failure (`adb.rs`).
pub(crate) fn arm_zip_write_fail() {
    TEST_ZIP_WRITE_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed zip-write failure; returns `true` once.
pub(crate) fn take_zip_write_fail() -> bool {
    TEST_ZIP_WRITE_FAIL.swap(false, Ordering::Relaxed)
}

static TEST_PROBE_REMOVE_FAIL: AtomicBool = AtomicBool::new(false);

/// Arms a one-shot install-dir write-probe removal failure (`install.rs`).
pub(crate) fn arm_probe_remove_fail() {
    TEST_PROBE_REMOVE_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed probe-removal failure; returns `true` once.
pub(crate) fn take_probe_remove_fail() -> bool {
    TEST_PROBE_REMOVE_FAIL.swap(false, Ordering::Relaxed)
}

/// Arms a one-shot resume-request timestamp failure (clock-before-epoch
/// `SystemTimeError`).
pub(crate) fn arm_resume_timestamp_failure() {
    TEST_RESUME_TS_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed timestamp failure; returns `true` once.
pub(crate) fn take_resume_timestamp_failure() -> bool {
    TEST_RESUME_TS_FAIL.swap(false, Ordering::Relaxed)
}

/// Arms a one-shot resume-request serialization failure.
pub(crate) fn arm_resume_serialize_failure() {
    TEST_RESUME_SER_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed serialize failure; returns `true` once.
pub(crate) fn take_resume_serialize_failure() -> bool {
    TEST_RESUME_SER_FAIL.swap(false, Ordering::Relaxed)
}

static TEST_SPAWN_BLOCKING_PANIC: AtomicBool = AtomicBool::new(false);

/// Arms a one-shot panic inside a `spawn_blocking` task — exercises the
/// `JoinError` `map_err` closures on the async command wrappers.
pub(crate) fn arm_spawn_blocking_panic() {
    TEST_SPAWN_BLOCKING_PANIC.store(true, Ordering::Relaxed);
}

/// Consumes the armed panic; returns `true` once.
pub(crate) fn take_spawn_blocking_panic() -> bool {
    TEST_SPAWN_BLOCKING_PANIC.swap(false, Ordering::Relaxed)
}

// ---------- registry.rs override ----------

static TEST_REGISTRY_WRITE_FAIL: AtomicBool = AtomicBool::new(false);

/// Arms the registry-write-failure override —
/// `registry::write_uninstall_entry` fails.
pub(crate) fn arm_registry_write_fail() {
    TEST_REGISTRY_WRITE_FAIL.store(true, Ordering::Relaxed);
}

/// Clears the registry-write-failure override.
pub(crate) fn disarm_registry_write_fail() {
    TEST_REGISTRY_WRITE_FAIL.store(false, Ordering::Relaxed);
}

/// Whether the registry write should fail.
pub(crate) fn registry_write_should_fail() -> bool {
    TEST_REGISTRY_WRITE_FAIL.load(Ordering::Relaxed)
}

/// Registry value name whose `set_value` should fail, if armed. Real HKCU
/// writes virtually never fail, so per-value injection is the only way to
/// exercise `write_uninstall_entry`'s error paths.
static TEST_REGISTRY_SET_FAIL: Mutex<Option<String>> = Mutex::new(None);
static TEST_REGISTRY_CREATE_FAIL: AtomicBool = AtomicBool::new(false);

/// Arms a `set_value` failure for the named registry value.
pub(crate) fn arm_registry_set_value_fail(name: &str) {
    *mutex_lock(&TEST_REGISTRY_SET_FAIL) = Some(name.to_string());
}

/// Disarms the `set_value` failure injection.
pub(crate) fn disarm_registry_set_value_fail() {
    *mutex_lock(&TEST_REGISTRY_SET_FAIL) = None;
}

/// Whether `set_value` for `name` should fail.
pub(crate) fn registry_set_value_should_fail(name: &str) -> bool {
    mutex_lock(&TEST_REGISTRY_SET_FAIL).as_deref() == Some(name)
}

/// Arms a one-shot `create_subkey` failure.
pub(crate) fn arm_registry_create_subkey_fail() {
    TEST_REGISTRY_CREATE_FAIL.store(true, Ordering::Relaxed);
}

/// Consumes the armed `create_subkey` failure; returns `true` once.
pub(crate) fn take_registry_create_subkey_fail() -> bool {
    TEST_REGISTRY_CREATE_FAIL.swap(false, Ordering::Relaxed)
}

// ---------- console.rs override ----------

static MB2WC_RESULTS: Mutex<std::collections::VecDeque<i32>> =
    Mutex::new(std::collections::VecDeque::new());

/// Queues scripted `MultiByteToWideChar` return values, consumed in order
/// by `console::decode_console_output`. An empty queue uses the real API.
pub(crate) fn push_mb2wc_results(values: &[i32]) {
    mutex_lock(&MB2WC_RESULTS).extend(values.iter().copied());
}

/// Pops the next scripted MB2WC result, or `None` for the real API.
pub(crate) fn take_mb2wc_result() -> Option<i32> {
    mutex_lock(&MB2WC_RESULTS).pop_front()
}

// ---------- uninstall.rs override ----------

static TEST_UNINSTALL_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Redirects the self-removal script's target directory so tests never
/// schedule deletion of the real install location.
pub(crate) fn uninstall_dir_override() -> Option<PathBuf> {
    mutex_lock(&TEST_UNINSTALL_DIR).clone()
}

/// Installs (`Some`) or clears (`None`) the uninstall-dir override.
pub(crate) fn set_uninstall_dir(dir: Option<PathBuf>) {
    *mutex_lock(&TEST_UNINSTALL_DIR) = dir;
}

// ---------- uninstall exit-code recorder ----------

static TEST_UNINSTALL_EXIT: AtomicU32 = AtomicU32::new(u32::MAX);

/// Records the exit code `run_uninstall` would have passed to
/// `std::process::exit` (which is cfg'd out under `cfg(test)`).
pub(crate) fn record_uninstall_exit(code: i32) {
    TEST_UNINSTALL_EXIT.store(u32::try_from(code).unwrap_or(u32::MAX), Ordering::Relaxed);
}

/// The last recorded uninstall exit code, if any.
pub(crate) fn uninstall_exit_code() -> Option<i32> {
    match TEST_UNINSTALL_EXIT.load(Ordering::Relaxed) {
        u32::MAX => None,
        code => i32::try_from(code).ok(),
    }
}

/// Resets the recorded uninstall exit code back to "none recorded".
/// Callers must hold `test_lock` — uninstall tests serialize on it.
pub(crate) fn clear_uninstall_exit() {
    TEST_UNINSTALL_EXIT.store(u32::MAX, Ordering::Relaxed);
}

// ---------- resume-request helpers ----------

/// Deletes leftover `android-ui-mcp-installer-resume-*` entries (files and
/// directories) in the temp dir so `take_resume_request` tests are
/// deterministic.
pub(crate) fn clean_resume_requests() {
    let temp = std::env::temp_dir();
    let _ = std::fs::read_dir(&temp).map(|entries| {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("android-ui-mcp-installer-resume-") {
                let path = entry.path();
                if path.is_dir() {
                    let _ = std::fs::remove_dir_all(&path);
                } else {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
    });
}

// ---------- network helpers ----------

/// Returns a port that was just released — connections to it are refused.
pub(crate) fn unused_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind failed");
    let port = listener.local_addr().expect("local_addr failed").port();
    drop(listener);
    port
}

/// Spawns a one-shot HTTP/1.1 server on `127.0.0.1` that answers a single
/// request with `status` (e.g. `"200 OK"`), `extra_headers`, and `body`.
/// `content_length` is the `Content-Length` value to advertise — `Some(n)`
/// writes the header (which may disagree with `body.len()` to simulate a
/// truncated response), `None` omits it entirely (body delimited by
/// `Connection: close`).
/// Returns the bound port. The server thread exits after one request.
pub(crate) fn spawn_http_server(
    status: &str,
    extra_headers: &[(&str, &str)],
    body: Vec<u8>,
    content_length: Option<u64>,
) -> u16 {
    use std::fmt::Write as _;
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind failed");
    let port = listener.local_addr().expect("local_addr failed").port();
    let status = status.to_string();
    let mut extra = String::new();
    for (k, v) in extra_headers {
        write!(extra, "{k}: {v}\r\n").expect("writing to a String cannot fail");
    }
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept failed");
        // Read the request head (headers end at CRLFCRLF).
        let mut buf = [0u8; 8192];
        let mut received = Vec::new();
        loop {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    received.extend_from_slice(&buf[..n]);
                    if received.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
            }
        }
        let length_header = content_length
            .map(|len| format!("Content-Length: {len}\r\n"))
            .unwrap_or_default();
        let head = format!("HTTP/1.1 {status}\r\n{extra}{length_header}Connection: close\r\n\r\n");
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&body);
        let _ = stream.flush();
    });
    port
}

#[cfg(test)]
mod tests {
    use super::*;
    use log::Log as _;
    use std::io::{Read as _, Write as _};

    /// The no-op logger's trait methods are exercised directly � in practice
    /// `log::set_logger` may lose the race to another logger, so these calls
    /// are the only guaranteed coverage for the impl.
    #[test]
    fn noop_logger_methods_are_callable() {
        let _guard = test_lock();
        let metadata = log::Metadata::builder()
            .target("test")
            .level(log::Level::Info)
            .build();
        assert!(NOOP_LOGGER.enabled(&metadata));
        let args = format_args!("noop");
        let record = log::Record::builder()
            .args(args)
            .level(log::Level::Info)
            .target("test")
            .module_path(Some("test_support"))
            .file(Some("test_support.rs"))
            .line(Some(1))
            .build();
        NOOP_LOGGER.log(&record);
        NOOP_LOGGER.flush();
    }

    /// Exercises both exits of the request-head read loop: a client that
    /// aborts mid-request (Ok(0)/Err arm) and a request head split across
    /// two writes (the "headers not complete yet" check evaluates false
    /// before the CRLFCRLF terminator arrives).
    #[test]
    fn http_server_read_loop_edges() {
        let _guard = test_lock();

        // (a) Partial request then close → server read hits the break arm.
        let port_a = spawn_http_server("200 OK", &[], b"ok".to_vec(), Some(2));
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port_a)).unwrap();
        let _ = s.write_all(b"GET / HTTP/1.1\r\n");
        drop(s);
        std::thread::sleep(std::time::Duration::from_millis(150));

        // (b) Head split into two writes → first read lacks the terminator.
        let port_b = spawn_http_server("200 OK", &[], b"ok".to_vec(), Some(2));
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port_b)).unwrap();
        let _ = s.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n");
        std::thread::sleep(std::time::Duration::from_millis(150));
        let _ = s.write_all(b"\r\n");
        std::thread::sleep(std::time::Duration::from_millis(150));
    }

    /// `extra_headers` are written into the response head verbatim.
    #[test]
    fn http_server_serves_custom_headers() {
        let _guard = test_lock();
        let port = spawn_http_server(
            "200 OK",
            &[("X-Test-Header", "hello")],
            b"body".to_vec(),
            Some(4),
        );
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let _ = stream.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n");
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.contains("X-Test-Header: hello"), "got: {response}");
        assert!(response.contains("body"), "got: {response}");
    }
}
