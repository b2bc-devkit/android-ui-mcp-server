//! Test-only helpers shared by the crate's unit tests.
//!
//! `std::env::set_var`/`remove_var` are `unsafe` on edition 2024 because
//! environment mutation is process-global. [`EnvGuard`] serializes every
//! test that mutates (or depends on) process-global state behind a single
//! mutex and restores all touched variables on drop.

use std::ffi::OsString;
use std::sync::{Mutex, MutexGuard};

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// No-op logger that reports every record as enabled. With the default
/// `NopLogger`, `enabled()` returns `false` and the `log` macros skip the
/// call entirely — leaving the call-site regions uncovered. Installing this
/// logger plus `LevelFilter::Trace` makes every `log::*` invocation evaluate
/// its arguments and reach `log()`, so argument expressions on their own
/// source lines (e.g. `install_dir.display()`) are actually executed.
struct TestLogger;

impl log::Log for TestLogger {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, _: &log::Record<'_>) {}

    fn flush(&self) {}
}

static TEST_LOGGER: TestLogger = TestLogger;
static LOG_INIT: std::sync::Once = std::sync::Once::new();

fn enable_test_logging() {
    LOG_INIT.call_once(|| {
        let _ = log::set_logger(&TEST_LOGGER);
        log::set_max_level(log::LevelFilter::Trace);
        let metadata = log::Metadata::builder()
            .level(log::Level::Trace)
            .target("mcp-common-test")
            .build();
        let _ = log::logger().enabled(&metadata);
        log::logger().flush();
    });
}

/// RAII guard holding the process-wide environment lock.
///
/// Any test that mutates environment variables — or calls code whose
/// behaviour depends on them (install dirs, client detection, shortcut
/// locations) — must hold an `EnvGuard` for its entire body so parallel
/// tests cannot observe torn state. The same lock also serializes tests
/// that mutate other process-global state read together with the
/// environment (e.g. the HKCU uninstall registry key), because
/// `find_existing_installations` consults both.
pub(crate) struct EnvGuard {
    _lock: MutexGuard<'static, ()>,
    saved: Vec<(String, Option<OsString>)>,
}

impl EnvGuard {
    /// Acquire the environment lock, blocking until any other guard is
    /// released.
    pub(crate) fn new() -> Self {
        enable_test_logging();
        Self {
            _lock: lock(),
            saved: Vec::new(),
        }
    }

    /// Set `key` to `value`, remembering the previous value for restore.
    pub(crate) fn set(&mut self, key: &str, value: impl AsRef<std::ffi::OsStr>) {
        self.save(key);
        // SAFETY: the caller holds the environment lock for the whole test,
        // so no other test can observe or mutate the environment while this
        // guard is alive.
        unsafe { std::env::set_var(key, value) };
    }

    /// Remove `key`, remembering the previous value for restore.
    pub(crate) fn remove(&mut self, key: &str) {
        self.save(key);
        // SAFETY: see `set`.
        unsafe { std::env::remove_var(key) };
    }

    fn save(&mut self, key: &str) {
        if !self.saved.iter().any(|(k, _)| k == key) {
            self.saved.push((key.to_string(), std::env::var_os(key)));
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (key, value) in self.saved.drain(..).rev() {
            match value {
                // SAFETY: the lock is still held while the guard drops.
                Some(v) => unsafe { std::env::set_var(key, &v) },
                // SAFETY: the lock is still held while the guard drops.
                None => unsafe { std::env::remove_var(key) },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EnvGuard;

    /// Removing a variable that was never set must restore the "unset"
    /// state on drop — exercises the `None` arm of the restore match.
    #[test]
    fn env_guard_restores_unset_variable() {
        let mut env = EnvGuard::new();
        env.remove("MCP_COMMON_TEST_DEFINITELY_UNSET_VAR");
        assert!(std::env::var_os("MCP_COMMON_TEST_DEFINITELY_UNSET_VAR").is_none());
    }
}
