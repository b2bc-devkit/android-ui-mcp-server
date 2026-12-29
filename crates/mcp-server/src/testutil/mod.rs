//! Test-support utilities — compiled into the library only for `cfg(test)`
//! or when the `test-util` feature is enabled (used by downstream crates'
//! test builds, e.g. `src-tauri` unit tests).
//!
//! Contents:
//! - [`fake_adb`]: an in-process fake ADB server implementing the subset of
//!   the `adb_client` smart-socket protocol that `AdbManager` uses
//!   (`host:*` services, `shell:`, `sync:`, `framebuffer:`, forwards,
//!   reverses). Tests get a fully programmable device without hardware.

// Test doubles prioritize protocol fidelity over micro-optimizations:
// mutex guards are held for simple state snapshots, IO buffers are
// intentionally stack-allocated, and bool flags mirror the wire protocol.
#![allow(
    clippy::significant_drop_tightening,
    clippy::manual_let_else,
    clippy::large_stack_arrays,
    clippy::fn_params_excessive_bools,
    clippy::match_same_arms,
    clippy::needless_pass_by_ref_mut,
    reason = "test-support fakes favor clarity over lint-driven rewrites"
)]

mod fake_adb;

pub use fake_adb::{FakeAdb, FakeDevice, ShellReply};

use std::ffi::OsString;
use std::net::SocketAddrV4;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};

/// ADB server address override installed by [`FakeAdb`]. Consulted by
/// `adb::adb_manager::adb_server_addr` before the env var and default.
static ADDR_OVERRIDE: Mutex<Option<SocketAddrV4>> = Mutex::new(None);

/// Serializes [`FakeAdb`] instances — the address override is process-global,
/// so only one fake ADB server may be active at a time. `FakeAdb::start`
/// blocks until any previous fake is dropped.
///
/// Canonical test-lock order: [`EnvGuard`] (ENV_LOCK) BEFORE this lock —
/// i.e. `emu_env()`/`EnvGuard::new()`/`jar_env()` first, then
/// `FakeAdb::start*`/`fake_adb_lock()`. Acquiring them in the reverse order
/// deadlocks: a test holding FAKE_ADB_LOCK blocks on ENV_LOCK while an
/// emulator-style test holding ENV_LOCK blocks on FAKE_ADB_LOCK.
static FAKE_ADB_LOCK: Mutex<()> = Mutex::new(());

/// Recover the guard even when a previous holder panicked (poisoned mutex) —
/// a panicking test must not wedge every later fake-ADB test.
fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Address override consulted by `adb_server_addr()`.
pub fn adb_addr_override() -> Option<SocketAddrV4> {
    *lock_unpoisoned(&ADDR_OVERRIDE)
}

pub(crate) fn set_adb_addr_override(addr: Option<SocketAddrV4>) {
    *lock_unpoisoned(&ADDR_OVERRIDE) = addr;
}

/// Guard keeping exactly one [`FakeAdb`] alive at a time; released on drop.
pub(crate) fn fake_adb_lock() -> MutexGuard<'static, ()> {
    // Enable trace-level logging for the whole test process: several
    // `AdbManager` methods pass helper calls (`net_serial`, `net_brief`,
    // `Instant::elapsed`, …) as `log::trace!/debug!` arguments, and those
    // argument expressions only execute when the log body runs. Without a
    // raised max level they stay at zero coverage.
    log::set_max_level(log::LevelFilter::Trace);
    // SAFETY-FREE: 'static because the mutex is a static.
    lock_unpoisoned(&FAKE_ADB_LOCK)
}

/// Serializes tests that own live scrcpy sessions against tests that trigger
/// app-wide scrcpy shutdown. `ScrcpySessionManager` is a process-global
/// singleton (`scrcpy()`), so `stop_all` — reached from `request_quit` and
/// `request_app_shutdown_inner` — kills sessions owned by
/// concurrently-running tests in OTHER crates/modules that do not share the
/// per-crate ADB test lock. Hold this for the whole lifetime of a session
/// (and in every test that can reach a quit/shutdown path).
static SCRCPY_TEST_LOCK: Mutex<()> = Mutex::new(());

/// Poison-tolerant guard for [`SCRCPY_TEST_LOCK`].
pub fn scrcpy_test_lock() -> MutexGuard<'static, ()> {
    lock_unpoisoned(&SCRCPY_TEST_LOCK)
}

/// Process-wide switch suspending the diagnostics stale-serial reaper —
/// the `snapshot_broadcaster` tick in `refresh_active_sessions` calls
/// `scrcpy.stop()` on every session whose serial is absent from the adb
/// device list it resolves at that moment. During parallel-test churn the
/// resolved address can be a *different* `FakeAdb` (or a dead port), so a
/// broadcaster tick can momentarily see none of the serials a live-preview
/// test registered and reap its session mid-run. Tests that hold scrcpy
/// sessions should hold a [`StaleReaperGuard`] for their duration.
static STALE_REAPER_SUSPENDED: AtomicBool = AtomicBool::new(false);

/// Suspend (`true`) or resume (`false`) the stale-serial reaper.
pub fn set_stale_reaper_suspended(suspended: bool) {
    STALE_REAPER_SUSPENDED.store(suspended, Ordering::SeqCst);
}

/// Whether the stale-serial reaper is currently suspended — consulted by
/// `diagnostics::refresh_active_sessions` in test/test-util builds.
pub(crate) fn stale_reaper_suspended() -> bool {
    STALE_REAPER_SUSPENDED.load(Ordering::SeqCst)
}

/// RAII guard suspending the stale-serial reaper until dropped.
#[derive(Debug)]
pub struct StaleReaperGuard {
    _private: (),
}

impl StaleReaperGuard {
    /// Suspend the reaper process-wide; resumes on drop.
    #[must_use]
    pub fn new() -> Self {
        set_stale_reaper_suspended(true);
        Self { _private: () }
    }
}

impl Default for StaleReaperGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for StaleReaperGuard {
    fn drop(&mut self) {
        set_stale_reaper_suspended(false);
    }
}

/// Set an environment variable for the duration of a test.
///
/// `std::env::set_var` is `unsafe` on edition 2024 because env mutation is
/// process-global; tests that need it must hold [`env_lock`] so parallel
/// tests don't observe torn state.
pub fn set_env(key: &str, value: impl AsRef<std::ffi::OsStr>) {
    // SAFETY: callers must hold `env_lock()` for the duration of the
    // mutation's effect; this helper documents the requirement but cannot
    // enforce it — see `EnvGuard`.
    unsafe { std::env::set_var(key, value) };
}

/// Remove an environment variable (same caveats as [`set_env`]).
pub fn remove_env(key: &str) {
    // SAFETY: see `set_env`.
    unsafe { std::env::remove_var(key) };
}

/// RAII guard that holds the process-wide env lock and restores touched
/// variables on drop. Use for any test that mutates the environment.
///
/// The guard itself is `Send`: the logical lock is a boolean plus condvar
/// rather than a stored `std::sync::MutexGuard` (which is thread-bound), so
/// shutdown-path tests may keep the sandbox active across `.await` points in
/// multi-threaded Tokio tests.
///
/// Lock-order rule: acquire ENV_LOCK before [`FAKE_ADB_LOCK`] (see its doc
/// comment). In `src-tauri` tests the outer guards (`scrcpy_test_lock`,
/// `adb_test_lock`) still come first — ENV then FAKE, `uia2_test_lock` last.
#[derive(Debug)]
pub struct EnvGuard {
    saved: Vec<(String, Option<OsString>)>,
}

static ENV_LOCK_BUSY: Mutex<bool> = Mutex::new(false);
static ENV_LOCK_COND: Condvar = Condvar::new();

impl EnvGuard {
    /// Acquire the env lock. While held, other `EnvGuard`s block — env
    /// mutations from different tests cannot interleave.
    pub fn new() -> Self {
        let mut busy = lock_unpoisoned(&ENV_LOCK_BUSY);
        while *busy {
            busy = ENV_LOCK_COND
                .wait(busy)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        *busy = true;
        drop(busy);
        Self { saved: Vec::new() }
    }

    /// Set `key` to `value`, remembering the previous value for restore.
    pub fn set(&mut self, key: &str, value: impl AsRef<std::ffi::OsStr>) {
        if !self.saved.iter().any(|(k, _)| k == key) {
            self.saved.push((key.to_string(), std::env::var_os(key)));
        }
        set_env(key, value);
    }

    /// Remove `key`, remembering the previous value for restore.
    pub fn remove(&mut self, key: &str) {
        if !self.saved.iter().any(|(k, _)| k == key) {
            self.saved.push((key.to_string(), std::env::var_os(key)));
        }
        remove_env(key);
    }
}

impl Default for EnvGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (key, value) in self.saved.drain(..).rev() {
            match value {
                Some(v) => {
                    // SAFETY: the environment lock is still held while the guard drops.
                    unsafe { std::env::set_var(&key, &v) };
                }
                None => remove_env(&key),
            }
        }
        *lock_unpoisoned(&ENV_LOCK_BUSY) = false;
        ENV_LOCK_COND.notify_one();
    }
}
