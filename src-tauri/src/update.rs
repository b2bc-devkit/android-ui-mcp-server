//! Application update orchestration.
//!
//! macOS and Linux builds are distributed through the `b2bc-devkit/homebrew-tap`
//! formula and Windows builds through the `b2bc-devkit/scoop-bucket` bucket, so
//! the package manager is the update transport on every supported platform.
//! Other operating systems are deliberately reported as unsupported until their
//! own package channels are implemented.
//!
//! The transports differ in one fundamental way: Homebrew can upgrade the
//! formula while the app is running, so the update installs in the background
//! and only the restart is user-triggered. The updater refreshes only this
//! tap's git checkout instead of global `brew update`: the global update lock
//! can remain pinned by an inherited file descriptor long after the original
//! brew process exits, which would otherwise make automatic updates permanently
//! report "another brew update process is already running". Scoop refuses to
//! update an app whose process is alive (and Windows locks the executable
//! anyway), so on Windows the check only discovers the target version —
//! download, install and relaunch all happen in the detached helper while the
//! app is down. The helper writes `update-result.json` next to the discovery
//! file; a failed upgrade surfaces as an error status at the next startup.

use serde::Serialize;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};
use tokio_util::sync::CancellationToken;

const FORMULA_FULL_NAME: &str = "b2bc-devkit/tap/android-ui-mcp-server";
const FORMULA_TOKEN: &str = "android-ui-mcp-server";
const TAP_NAME: &str = "b2bc-devkit/tap";
const TAP_BRANCH: &str = "main";
const PACKAGE_MANAGER_HOMEBREW: &str = "homebrew";
const PACKAGE_MANAGER_SCOOP: &str = "scoop";
const UPDATE_RESULT_FILE_NAME: &str = "update-result.json";
#[cfg(any(target_os = "windows", test))]
const POWERSHELL_LOG_TAIL_CHARS: usize = 4000;
#[cfg(not(test))]
const AUTO_UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
#[cfg(not(test))]
const AUTO_UPDATE_INITIAL_DELAY: Duration = Duration::from_secs(15);
const ERROR_OUTPUT_TAIL_LINES: usize = 12;
#[cfg(not(test))]
const TAP_PULL_RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(5)];
#[cfg(test)]
const TAP_PULL_RETRY_DELAYS: [Duration; 2] = [Duration::ZERO, Duration::ZERO];

/// Update lifecycle phase mirrored by the React UI.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AppUpdatePhase {
    Unsupported,
    Unchecked,
    Checking,
    UpToDate,
    Installing,
    ReadyToRestart,
    Error,
}

/// User-facing update state. `currentVersion` is the version of the running
/// process; `availableVersion` is the version Homebrew installed once the
/// update has been downloaded and staged for restart.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppUpdateStatus {
    pub phase: AppUpdatePhase,
    pub current_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package_manager: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_at_ms: Option<u64>,
}

/// One command invocation needed by the updater. Commands are data (rather
/// than shell strings) so tests can inspect them and production never needs
/// shell expansion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct UpdateCommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// Completed output of an updater command.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct UpdateCommandOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl UpdateCommandOutput {
    fn succeeded(&self) -> bool {
        self.exit_code == Some(0)
    }
}

/// Synchronous process runner abstraction. Homebrew operations are blocking
/// and infrequent; the updater schedules them on `spawn_blocking`.
pub(crate) trait UpdateCommandRunner: Send + Sync {
    /// Runs `spec` to completion and returns its captured output.
    fn run(&self, spec: &UpdateCommandSpec) -> Result<UpdateCommandOutput, String>;
}

/// Production runner backed by `std::process::Command`.
#[derive(Debug)]
struct ProcessCommandRunner;

impl UpdateCommandRunner for ProcessCommandRunner {
    fn run(&self, spec: &UpdateCommandSpec) -> Result<UpdateCommandOutput, String> {
        let output = mcp_server::process::silent_command(&spec.program)
            .args(&spec.args)
            .envs(spec.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("failed to start {}: {error}", spec.program))?;
        Ok(UpdateCommandOutput {
            exit_code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

/// The restart handoff receives the version the update is moving to. The
/// macOS helper ignores it (the formula is already upgraded in place); the
/// Windows helper needs it to verify the staged Scoop install.
type RestartLauncher = dyn Fn(&str) -> Result<(), String> + Send + Sync;

/// Runs the package-manager uninstall choreography in a detached helper.
/// Invoked right before the app quits; the helper outlives the process.
type UninstallLauncher = dyn Fn() -> Result<(), String> + Send + Sync;

/// Package manager carrying the install. Drives check/install semantics and
/// the restart helper shape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum UpdateTransport {
    Homebrew,
    Scoop,
}

impl UpdateTransport {
    const fn package_manager_name(self) -> &'static str {
        match self {
            Self::Homebrew => PACKAGE_MANAGER_HOMEBREW,
            Self::Scoop => PACKAGE_MANAGER_SCOOP,
        }
    }
}

/// Scoop installation layout below the per-user (or global) root directory.
/// Derived from the running executable path so custom `SCOOP` locations and
/// global (`ProgramData`) installs are both covered.
#[derive(Clone, Debug, Eq, PartialEq)]
struct ScoopContext {
    root: PathBuf,
    global: bool,
}

impl ScoopContext {
    fn scoop_ps1(&self) -> PathBuf {
        windows_join(
            &self.root,
            &["apps", "scoop", "current", "bin", "scoop.ps1"],
        )
    }

    fn buckets_dir(&self) -> PathBuf {
        // The buckets directory is the one path the updater itself reads
        // through `std::fs`, so it must use host-native separators.
        self.root.join("buckets")
    }

    #[cfg(any(target_os = "windows", test))]
    fn app_dir(&self) -> PathBuf {
        windows_join(&self.root, &["apps", FORMULA_TOKEN])
    }

    fn shims_dir(&self) -> PathBuf {
        windows_join(&self.root, &["shims"])
    }
}

/// Join path segments with the Windows separator regardless of the host
/// platform. These paths are only ever consumed by PowerShell and Windows
/// process creation; joining explicitly keeps the generated commands and
/// scripts byte-identical when tests exercise them on macOS/Linux.
fn windows_join(root: &Path, segments: &[&str]) -> PathBuf {
    let mut path = root.to_string_lossy().into_owned();
    for segment in segments {
        path.push('\\');
        path.push_str(segment);
    }
    PathBuf::from(path)
}

/// Transport-specific configuration. Bundling the variant data makes it
/// impossible to end up with a Scoop transport missing its context.
#[derive(Clone, Debug)]
enum TransportConfig {
    Homebrew { brew_program: String },
    Scoop(ScoopContext),
}

impl TransportConfig {
    const fn transport(&self) -> UpdateTransport {
        match self {
            Self::Homebrew { .. } => UpdateTransport::Homebrew,
            Self::Scoop(_) => UpdateTransport::Scoop,
        }
    }
}

#[derive(Debug)]
struct UpdaterState {
    status: AppUpdateStatus,
    operation_in_progress: bool,
}

struct AppUpdaterDeps {
    config: Option<TransportConfig>,
    runner: Arc<dyn UpdateCommandRunner>,
    restart_launcher: Arc<RestartLauncher>,
    uninstall_launcher: Arc<UninstallLauncher>,
    check_interval: Duration,
    initial_check_delay: Duration,
}

/// Shared updater handle. Cloning is cheap; all state and synchronization live
/// in the shared inner objects.
#[derive(Clone)]
pub(crate) struct AppUpdater {
    state: Arc<Mutex<UpdaterState>>,
    runner: Arc<dyn UpdateCommandRunner>,
    restart_launcher: Arc<RestartLauncher>,
    uninstall_launcher: Arc<UninstallLauncher>,
    config: Option<TransportConfig>,
    check_interval: Duration,
    initial_check_delay: Duration,
}

impl fmt::Debug for AppUpdater {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AppUpdater")
            .field("status", &self.status())
            .field("config", &self.config)
            .field("check_interval", &self.check_interval)
            .field("initial_check_delay", &self.initial_check_delay)
            .finish_non_exhaustive()
    }
}

impl AppUpdater {
    /// Construct the production updater for this process. In test builds this
    /// intentionally resolves to unsupported so unit tests never mutate the
    /// developer's real package manager installation.
    #[cfg(not(test))]
    pub(crate) fn detect() -> Self {
        let config = detect_transport_config();
        let restart_launcher: Arc<RestartLauncher> = match &config {
            Some(TransportConfig::Scoop(scoop)) => {
                let scoop = scoop.clone();
                let result_file = update_result_file_path();
                Arc::new(move |target_version| {
                    let Some(result_file) = result_file.as_deref() else {
                        return Err(
                            "cannot stage the Scoop update: no per-user data directory".to_string()
                        );
                    };
                    spawn_scoop_restart_helper(&scoop, result_file, target_version)
                })
            }
            _ => Arc::new(|_| spawn_brew_restart_helper()),
        };
        let uninstall_launcher: Arc<UninstallLauncher> = match &config {
            Some(TransportConfig::Scoop(scoop)) => {
                let scoop = scoop.clone();
                Arc::new(move || spawn_scoop_uninstall_helper(&scoop))
            }
            Some(TransportConfig::Homebrew { brew_program }) => {
                let brew_program = brew_program.clone();
                Arc::new(move || spawn_brew_uninstall_helper(&brew_program))
            }
            None => Arc::new(|| {
                Err("automatic uninstall is not supported on this installation".to_string())
            }),
        };
        let updater = Self::new(AppUpdaterDeps {
            config,
            runner: Arc::new(ProcessCommandRunner),
            restart_launcher,
            uninstall_launcher,
            check_interval: AUTO_UPDATE_CHECK_INTERVAL,
            initial_check_delay: AUTO_UPDATE_INITIAL_DELAY,
        });
        updater.consume_staged_update_result();
        updater
    }

    /// Surface the outcome of the Scoop staged upgrade attempt that ran while
    /// this process was down. The result file is single-shot: it is deleted
    /// whether it reports success or failure, so only the startup immediately
    /// following the upgrade observes it.
    #[cfg(not(test))]
    fn consume_staged_update_result(&self) {
        if !matches!(self.config, Some(TransportConfig::Scoop(_))) {
            return;
        }
        let Some(path) = update_result_file_path() else {
            return;
        };
        let Some(result) = consume_update_result_file(&path) else {
            return;
        };
        if result.success {
            return;
        }
        let detail = output_tail(&result.log);
        let message = if detail.is_empty() {
            format!(
                "The staged Scoop update to {} did not complete.",
                result.target_version
            )
        } else {
            format!(
                "The staged Scoop update to {} did not complete: {detail}",
                result.target_version
            )
        };
        self.mark_check_error(message);
    }

    /// Test-build detector — always unsupported, making `AppRuntime::new` safe
    /// even when tests run on a machine where the formula is installed.
    #[cfg(test)]
    pub(crate) fn detect() -> Self {
        Self::unsupported_for_test()
    }

    fn new(deps: AppUpdaterDeps) -> Self {
        let status = deps.config.as_ref().map_or_else(
            || AppUpdateStatus {
                phase: AppUpdatePhase::Unsupported,
                current_version: env!("CARGO_PKG_VERSION").to_string(),
                available_version: None,
                package_manager: None,
                message: Some(
                    "Automatic updates are available only for the Homebrew installation on macOS/Linux or the Scoop installation on Windows."
                        .to_string(),
                ),
                checked_at_ms: None,
            },
            |config| AppUpdateStatus {
                phase: AppUpdatePhase::Unchecked,
                current_version: env!("CARGO_PKG_VERSION").to_string(),
                available_version: None,
                package_manager: Some(config.transport().package_manager_name().to_string()),
                message: None,
                checked_at_ms: None,
            },
        );
        Self {
            state: Arc::new(Mutex::new(UpdaterState {
                status,
                operation_in_progress: false,
            })),
            runner: deps.runner,
            restart_launcher: deps.restart_launcher,
            uninstall_launcher: deps.uninstall_launcher,
            config: deps.config,
            check_interval: deps.check_interval,
            initial_check_delay: deps.initial_check_delay,
        }
    }

    /// Updater used by `AppRuntime::for_test`: supported operations all report
    /// unsupported before touching the runner.
    #[cfg(test)]
    pub(crate) fn unsupported_for_test() -> Self {
        Self::new(AppUpdaterDeps {
            config: None,
            runner: Arc::new(ProcessCommandRunner),
            restart_launcher: Arc::new(|_: &str| Ok(())),
            uninstall_launcher: Arc::new(|| Ok(())),
            check_interval: Duration::from_secs(60),
            initial_check_delay: Duration::from_secs(60),
        })
    }

    /// Supported Homebrew updater with injectable commands/restart behavior
    /// for unit and command-dispatch tests.
    #[cfg(test)]
    pub(crate) fn for_test(
        runner: Arc<dyn UpdateCommandRunner>,
        restart_launcher: Arc<RestartLauncher>,
        check_interval: Duration,
        initial_check_delay: Duration,
    ) -> Self {
        Self::new(AppUpdaterDeps {
            config: Some(TransportConfig::Homebrew {
                brew_program: "brew-test".to_string(),
            }),
            runner,
            restart_launcher,
            uninstall_launcher: Arc::new(|| Ok(())),
            check_interval,
            initial_check_delay,
        })
    }

    /// Supported Scoop updater rooted at a test-controlled directory tree.
    #[cfg(test)]
    pub(crate) fn for_test_scoop(
        runner: Arc<dyn UpdateCommandRunner>,
        restart_launcher: Arc<RestartLauncher>,
        scoop_root: PathBuf,
    ) -> Self {
        Self::new(AppUpdaterDeps {
            config: Some(TransportConfig::Scoop(ScoopContext {
                root: scoop_root,
                global: false,
            })),
            runner,
            restart_launcher,
            uninstall_launcher: Arc::new(|| Ok(())),
            check_interval: Duration::from_secs(60),
            initial_check_delay: Duration::ZERO,
        })
    }

    /// Ready-to-restart updater for tests that only exercise the restart handoff.
    #[cfg(test)]
    pub(crate) fn ready_for_test(restart_launcher: Arc<RestartLauncher>) -> Self {
        let updater = Self::for_test(
            Arc::new(ProcessCommandRunner),
            restart_launcher,
            Duration::from_secs(60),
            Duration::from_secs(60),
        );
        updater.mark_ready_to_restart("999.0.0".to_string());
        updater
    }

    /// Current snapshot of the update state machine.
    pub(crate) fn status(&self) -> AppUpdateStatus {
        lock_state(&self.state).status.clone()
    }

    /// Check Homebrew for an update. When one is available this immediately
    /// downloads and installs it with `brew upgrade`, matching the Devin/VS
    /// Code background-update model: the only user action needed afterwards is
    /// "Restart to Update".
    pub(crate) async fn check_for_updates(&self) -> Result<AppUpdateStatus, String> {
        self.ensure_supported()?;
        if self.status().phase == AppUpdatePhase::ReadyToRestart {
            return Ok(self.status());
        }
        let Some(_operation) = self.try_begin_operation() else {
            return Ok(self.status());
        };

        self.mark_checking();
        let available_version = match self.fetch_available_version().await {
            Ok(version) => version,
            Err(error) => {
                self.mark_check_error(error.clone());
                return Err(error);
            }
        };

        let Some(version) = available_version else {
            self.mark_up_to_date();
            return Ok(self.status());
        };

        // Scoop cannot touch the installation while this process is alive, so
        // the Windows update is staged: the check goes straight to
        // ready-to-restart and the detached helper performs the actual upgrade
        // once the app has exited. Homebrew upgrades in place while running,
        // so only the restart remains.
        if matches!(self.config, Some(TransportConfig::Scoop(_))) {
            self.mark_ready_to_restart(version);
            return Ok(self.status());
        }

        self.mark_installing(version);
        match self.install_latest().await {
            Ok(installed_version) => {
                self.mark_ready_to_restart(installed_version);
                Ok(self.status())
            }
            Err(error) => {
                self.mark_install_error(error.clone());
                Err(error)
            }
        }
    }

    /// Retry installation of the version already discovered by a previous
    /// check. Used after a download/install failure; check failures have no
    /// `availableVersion` and must be retried through `check_for_updates`.
    /// Scoop has no background install phase — installation happens inside
    /// the restart helper — so there is nothing to retry here.
    pub(crate) async fn install_update(&self) -> Result<AppUpdateStatus, String> {
        self.ensure_supported()?;
        if self.status().phase == AppUpdatePhase::ReadyToRestart {
            return Ok(self.status());
        }
        if matches!(self.config, Some(TransportConfig::Scoop(_))) {
            return Ok(self.status());
        }
        let Some(version) = self.status().available_version else {
            return Err("No discovered update is available to install".to_string());
        };
        let Some(_operation) = self.try_begin_operation() else {
            return Ok(self.status());
        };

        self.mark_installing(version);
        match self.install_latest().await {
            Ok(installed_version) => {
                self.mark_ready_to_restart(installed_version);
                Ok(self.status())
            }
            Err(error) => {
                self.mark_install_error(error.clone());
                Err(error)
            }
        }
    }

    /// Spawn the platform restart helper after the update target is known.
    /// The caller is responsible for the coordinated shutdown that lets the
    /// helper launch the newly installed binary — on Windows it additionally
    /// performs the whole Scoop upgrade before relaunching.
    pub(crate) fn restart_to_update(&self) -> Result<(), String> {
        self.ensure_supported()?;
        let status = self.status();
        if status.phase != AppUpdatePhase::ReadyToRestart {
            return Err("No installed update is ready for restart".to_string());
        }
        let Some(version) = status.available_version else {
            return Err("No installed update is ready for restart".to_string());
        };
        (self.restart_launcher)(&version)
    }

    /// Spawn the detached helper that removes the package-manager
    /// installation once this process has exited. The caller coordinates the
    /// shutdown — the helper only outlives it. Unsupported installations
    /// (development builds, manual copies) have no removal choreography.
    pub(crate) fn uninstall(&self) -> Result<(), String> {
        self.ensure_supported()?;
        (self.uninstall_launcher)()
    }

    /// Periodic background checker. The first check is delayed slightly so app
    /// startup stays responsive; failures are retained in the status for the
    /// next UI poll and retried at the normal interval.
    pub(crate) async fn run_auto_update_loop(&self, cancel: CancellationToken) {
        if self.status().phase == AppUpdatePhase::Unsupported {
            return;
        }
        tokio::select! {
            () = cancel.cancelled() => return,
            () = tokio::time::sleep(self.initial_check_delay) => {}
        }
        loop {
            if let Err(error) = self.check_for_updates().await {
                log::warn!("[UPDATE] automatic check/install failed: {error}");
            }
            tokio::select! {
                () = cancel.cancelled() => break,
                () = tokio::time::sleep(self.check_interval) => {}
            }
        }
    }

    fn ensure_supported(&self) -> Result<(), String> {
        if self.status().phase == AppUpdatePhase::Unsupported {
            return Err(
                "Automatic updates are available only for the Homebrew installation on macOS/Linux or the Scoop installation on Windows."
                    .to_string(),
            );
        }
        Ok(())
    }

    fn try_begin_operation(&self) -> Option<OperationGuard> {
        let mut state = lock_state(&self.state);
        if state.operation_in_progress {
            return None;
        }
        state.operation_in_progress = true;
        drop(state);
        Some(OperationGuard {
            state: Arc::clone(&self.state),
        })
    }

    fn mark_checking(&self) {
        let mut state = lock_state(&self.state);
        state.status.phase = AppUpdatePhase::Checking;
        state.status.message = None;
    }

    fn mark_up_to_date(&self) {
        let mut state = lock_state(&self.state);
        state.status.phase = AppUpdatePhase::UpToDate;
        state.status.available_version = None;
        state.status.message = None;
        state.status.checked_at_ms = Some(now_unix_ms());
    }

    fn mark_installing(&self, version: String) {
        let mut state = lock_state(&self.state);
        state.status.phase = AppUpdatePhase::Installing;
        state.status.available_version = Some(version);
        state.status.message = None;
    }

    fn mark_ready_to_restart(&self, version: String) {
        let mut state = lock_state(&self.state);
        state.status.phase = AppUpdatePhase::ReadyToRestart;
        state.status.available_version = Some(version);
        state.status.message = None;
        state.status.checked_at_ms = Some(now_unix_ms());
    }

    fn mark_check_error(&self, error: String) {
        let mut state = lock_state(&self.state);
        state.status.phase = AppUpdatePhase::Error;
        state.status.available_version = None;
        state.status.message = Some(error);
        state.status.checked_at_ms = Some(now_unix_ms());
    }

    fn mark_install_error(&self, error: String) {
        let mut state = lock_state(&self.state);
        state.status.phase = AppUpdatePhase::Error;
        state.status.message = Some(error);
        state.status.checked_at_ms = Some(now_unix_ms());
    }

    async fn fetch_available_version(&self) -> Result<Option<String>, String> {
        match self.config.clone() {
            Some(TransportConfig::Homebrew { .. }) => self.fetch_brew_available_version().await,
            Some(TransportConfig::Scoop(scoop)) => self.fetch_scoop_available_version(&scoop).await,
            None => Err("automatic updates are not supported on this installation".to_string()),
        }
    }

    async fn fetch_brew_available_version(&self) -> Result<Option<String>, String> {
        self.refresh_homebrew_tap().await?;
        let cask = self.fetch_formula_status().await?;
        if cask.outdated && cask.current_version != cask.installed_version {
            Ok(Some(cask.current_version))
        } else {
            Ok(None)
        }
    }

    /// Refresh Scoop's view of the world and read the newest manifest version
    /// any local bucket offers for the app. `scoop update` without arguments
    /// git-pulls Scoop itself and every bucket; the newest manifest wins when
    /// the bucket was added under more than one name.
    async fn fetch_scoop_available_version(
        &self,
        scoop: &ScoopContext,
    ) -> Result<Option<String>, String> {
        let refresh_output = self.run_command(scoop_refresh_spec(scoop)).await?;
        if !refresh_output.succeeded() {
            return Err(command_failure("scoop update", &refresh_output));
        }
        let Some(manifest_version) = scan_scoop_manifest_version(&scoop.buckets_dir())? else {
            return Err(format!(
                "no Scoop bucket provides {FORMULA_TOKEN}; reinstall with `scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket`"
            ));
        };
        if is_newer_version(&manifest_version, env!("CARGO_PKG_VERSION")) {
            Ok(Some(manifest_version))
        } else {
            Ok(None)
        }
    }

    async fn install_latest(&self) -> Result<String, String> {
        let upgrade_output = self.run_brew(BrewCommand::Upgrade).await?;
        let cask = self.fetch_formula_status().await?;
        if !cask.outdated && cask.current_version == cask.installed_version {
            return Ok(cask.installed_version);
        }
        if upgrade_output.succeeded() {
            Err(format!(
                "brew upgrade completed, but {FORMULA_FULL_NAME} is still at {} (expected {})",
                cask.installed_version, cask.current_version
            ))
        } else {
            Err(command_failure("brew upgrade", &upgrade_output))
        }
    }

    /// Refresh only the third-party tap that carries this formula. Running
    /// global `brew update` here is both broader than necessary and fragile:
    /// its lock is held on a file descriptor inherited by subprocesses, so a
    /// stray daemon can keep every later update locked out indefinitely.
    /// A fast-forward pull of this tap is the same metadata refresh Homebrew
    /// would perform for the formula, while git's own repository locks still
    /// serialize concurrent writers.
    async fn refresh_homebrew_tap(&self) -> Result<(), String> {
        let repo_output = self.run_brew(BrewCommand::TapRepository).await?;
        if !repo_output.succeeded() {
            return Err(command_failure("brew --repository", &repo_output));
        }
        let tap_repository = repo_output
            .stdout
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .ok_or_else(|| format!("brew --repository returned no path for {TAP_NAME}"))?;
        let spec = git_tap_pull_spec(tap_repository);
        let mut last_error = String::new();
        for attempt in 0..=TAP_PULL_RETRY_DELAYS.len() {
            let pull_output = self.run_command(spec.clone()).await?;
            if pull_output.succeeded() {
                return Ok(());
            }
            last_error = command_failure("git pull for the Homebrew tap", &pull_output);
            let Some(delay) = TAP_PULL_RETRY_DELAYS.get(attempt) else {
                break;
            };
            if !is_git_contention_failure(&pull_output) {
                break;
            }
            tokio::time::sleep(*delay).await;
        }
        Err(last_error)
    }

    async fn fetch_formula_status(&self) -> Result<BrewPackageStatus, String> {
        let output = self.run_brew(BrewCommand::Info).await?;
        if !output.succeeded() {
            return Err(command_failure("brew info", &output));
        }
        parse_brew_formula_status(&output.stdout)
    }

    async fn run_brew(&self, command: BrewCommand) -> Result<UpdateCommandOutput, String> {
        self.run_command(self.brew_spec(command)).await
    }

    async fn run_command(&self, spec: UpdateCommandSpec) -> Result<UpdateCommandOutput, String> {
        let runner = Arc::clone(&self.runner);
        match tokio::task::spawn_blocking(move || runner.run(&spec)).await {
            Ok(result) => result,
            Err(error) => Err(format!("update command worker failed: {error}")),
        }
    }

    fn brew_spec(&self, command: BrewCommand) -> UpdateCommandSpec {
        let brew_program = match &self.config {
            Some(TransportConfig::Homebrew { brew_program }) => brew_program.clone(),
            _ => "brew".to_string(),
        };
        let args = match command {
            BrewCommand::TapRepository => vec!["--repository", TAP_NAME],
            BrewCommand::Info => vec!["info", "--json=v2", FORMULA_FULL_NAME],
            BrewCommand::Upgrade => vec!["upgrade", FORMULA_FULL_NAME],
        }
        .into_iter()
        .map(str::to_string)
        .collect();
        // GUI apps often inherit a minimal PATH. Homebrew itself is
        // executed by absolute path when detected, but its download helpers
        // may shell out to `gh`/`git`; make the supported brew prefix bin
        // directories available without shell interpolation. Nonexistent
        // directories in PATH are ignored, so the macOS and Linux prefixes
        // can be listed unconditionally.
        let env = vec![
            ("PATH".to_string(), homebrew_path_env()),
            ("HOMEBREW_NO_ENV_HINTS".to_string(), "1".to_string()),
            // Every brew invocation here is a query or the explicit upgrade;
            // none may cascade into the global update lock described above.
            ("HOMEBREW_NO_AUTO_UPDATE".to_string(), "1".to_string()),
        ];
        UpdateCommandSpec {
            program: brew_program,
            args,
            env,
        }
    }
}

impl Drop for OperationGuard {
    fn drop(&mut self) {
        lock_state(&self.state).operation_in_progress = false;
    }
}

struct OperationGuard {
    state: Arc<Mutex<UpdaterState>>,
}

fn lock_state(state: &Mutex<UpdaterState>) -> MutexGuard<'_, UpdaterState> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BrewCommand {
    TapRepository,
    Info,
    Upgrade,
}

fn homebrew_path_env() -> String {
    let inherited_path = std::env::var("PATH").unwrap_or_default();
    format!("/opt/homebrew/bin:/usr/local/bin:/home/linuxbrew/.linuxbrew/bin:{inherited_path}")
}

fn git_tap_pull_spec(tap_repository: &str) -> UpdateCommandSpec {
    UpdateCommandSpec {
        program: "git".to_string(),
        args: [
            "-C",
            tap_repository,
            "pull",
            "--ff-only",
            "--quiet",
            "--no-tags",
            "origin",
            TAP_BRANCH,
        ]
        .into_iter()
        .map(str::to_string)
        .collect(),
        env: vec![
            ("PATH".to_string(), homebrew_path_env()),
            ("GIT_TERMINAL_PROMPT".to_string(), "0".to_string()),
        ],
    }
}

fn is_git_contention_failure(output: &UpdateCommandOutput) -> bool {
    let combined = format!("{} {}", output.stderr, output.stdout).to_lowercase();
    combined.contains("index.lock")
        || combined.contains("unable to lock")
        || combined.contains("cannot lock")
        || combined.contains("another process")
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct BrewPackageStatus {
    installed_version: String,
    current_version: String,
    outdated: bool,
}

#[derive(Debug, serde::Deserialize)]
struct BrewInfoPayload {
    #[serde(default)]
    formulae: Vec<BrewInfoFormula>,
}

#[derive(Debug, serde::Deserialize)]
struct BrewInfoFormula {
    name: Option<String>,
    full_name: Option<String>,
    versions: Option<BrewInfoVersions>,
    installed: Option<Vec<BrewInfoInstalled>>,
    linked_keg: Option<String>,
    outdated: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
struct BrewInfoVersions {
    stable: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct BrewInfoInstalled {
    version: Option<String>,
}

fn parse_brew_formula_status(input: &str) -> Result<BrewPackageStatus, String> {
    let payload: BrewInfoPayload = serde_json::from_str(input)
        .map_err(|error| format!("brew info returned invalid JSON: {error}"))?;
    let formula = payload
        .formulae
        .iter()
        .find(|candidate| {
            candidate.name.as_deref() == Some(FORMULA_TOKEN)
                || candidate.full_name.as_deref() == Some(FORMULA_FULL_NAME)
        })
        .ok_or_else(|| format!("brew info did not include {FORMULA_FULL_NAME}"))?;
    // `linked_keg` is the versioned Cellar directory Homebrew currently links
    // into the prefix; it is null when the user unlinked the formula, so fall
    // back to the first poured keg in that case.
    let installed_version = formula
        .linked_keg
        .clone()
        .filter(|version| !version.is_empty())
        .or_else(|| {
            formula
                .installed
                .as_ref()
                .and_then(|kegs| kegs.first())
                .and_then(|keg| keg.version.clone())
        })
        .filter(|version| !version.is_empty())
        .ok_or_else(|| format!("{FORMULA_FULL_NAME} is not installed through Homebrew"))?;
    let current_version = formula
        .versions
        .as_ref()
        .and_then(|versions| versions.stable.clone())
        .filter(|version| !version.is_empty())
        .ok_or_else(|| format!("brew info did not report a version for {FORMULA_FULL_NAME}"))?;
    Ok(BrewPackageStatus {
        installed_version,
        current_version,
        outdated: formula.outdated.unwrap_or(false),
    })
}

fn command_failure(action: &str, output: &UpdateCommandOutput) -> String {
    let code = output
        .exit_code
        .map_or_else(|| "signal".to_string(), |code| code.to_string());
    let detail = output_tail(&output.stderr);
    let detail = if detail.is_empty() {
        output_tail(&output.stdout)
    } else {
        detail
    };
    if detail.is_empty() {
        format!("{action} failed (exit {code})")
    } else {
        format!("{action} failed (exit {code}): {detail}")
    }
}

fn output_tail(output: &str) -> String {
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let start = lines.len().saturating_sub(ERROR_OUTPUT_TAIL_LINES);
    lines[start..].join("\n")
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

fn is_homebrew_managed_executable(path: &Path) -> bool {
    let normalized = path.to_string_lossy();
    // Formula installs live in the versioned Cellar and surface through two
    // symlinks: the prefix bin directory (terminal launches) and the stable
    // opt link (`brew services` launches through `opt_bin`). `current_exe`
    // does not reliably resolve symlinks on macOS, so all three shapes must
    // be recognized. Both prefixes are covered: /opt/homebrew (Apple
    // Silicon) and /usr/local (Intel).
    normalized.contains("/Cellar/android-ui-mcp-server/")
        || normalized.contains("/opt/android-ui-mcp-server/")
        || normalized.ends_with("/homebrew/bin/android-ui-mcp-server")
        || normalized.ends_with("/local/bin/android-ui-mcp-server")
        || normalized.ends_with("/.linuxbrew/bin/android-ui-mcp-server")
}

#[cfg(not(test))]
fn is_homebrew_managed_install() -> bool {
    if !cfg!(any(target_os = "macos", target_os = "linux")) {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    is_homebrew_managed_executable(&exe)
}

#[cfg(not(test))]
fn detect_brew_program() -> String {
    for candidate in [
        "/opt/homebrew/bin/brew",
        "/usr/local/bin/brew",
        "/home/linuxbrew/.linuxbrew/bin/brew",
    ] {
        if Path::new(candidate).is_file() {
            return candidate.to_string();
        }
    }
    "brew".to_string()
}

/// Resolve the stable launch path for the formula-installed binary. The
/// versioned Cellar path changes on every upgrade, so relaunching must go
/// through the prefix bin symlink. The prefix is derived from the running
/// executable when possible (covers /usr/local Intel installs); it falls
/// back to the dominant Apple Silicon prefix.
#[cfg(all(any(target_os = "macos", target_os = "linux"), not(test)))]
fn brew_bin_launch_path() -> String {
    const APP_BIN: &str = "android-ui-mcp-server";
    if let Ok(exe) = std::env::current_exe() {
        let normalized = exe.to_string_lossy();
        // Both markers include the package name so the prefix cut cannot
        // match the leading "/opt" of the Homebrew prefix itself.
        for marker in [
            "/Cellar/android-ui-mcp-server",
            "/opt/android-ui-mcp-server",
        ] {
            if let Some(prefix_end) = normalized.find(marker) {
                return format!("{}/bin/{APP_BIN}", &normalized[..prefix_end]);
            }
        }
        if normalized.ends_with(&format!("/bin/{APP_BIN}")) {
            return normalized.into_owned();
        }
    }
    if cfg!(target_os = "linux") {
        format!("/home/linuxbrew/.linuxbrew/bin/{APP_BIN}")
    } else {
        format!("/opt/homebrew/bin/{APP_BIN}")
    }
}

/// Launch the updated binary only after this process exits. The shell script
/// is fixed and the PID/launch path are passed as separate arguments — no
/// user-controlled input is interpolated into a shell command. When the app
/// runs under `brew services` (launchd `keep_alive` on macOS, systemd
/// `Restart=always` on Linux) the service manager also relaunches it; the
/// single-instance guard makes the two relaunch paths converge.
#[cfg(all(any(target_os = "macos", target_os = "linux"), not(test)))]
fn spawn_brew_restart_helper() -> Result<(), String> {
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(
            "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; \
             exec \"$2\"",
        )
        .arg("android-ui-mcp-server-update-restart")
        .arg(std::process::id().to_string())
        .arg(brew_bin_launch_path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("failed to spawn update restart helper: {error}"))
}

#[cfg(all(not(any(target_os = "macos", target_os = "linux")), not(test)))]
fn spawn_brew_restart_helper() -> Result<(), String> {
    Err("restart-assisted updates are currently implemented only on macOS and Linux".to_string())
}

/// Per-user data directory removed by the uninstall helpers — the parent of
/// the discovery/update-result files. Best-effort cleanup: removal failures
/// must not block the package uninstall itself. Only the macOS/Linux/Windows
/// spawn helpers consume it; compiling it elsewhere would be dead code.
#[cfg(all(
    any(target_os = "macos", target_os = "linux", target_os = "windows"),
    not(test)
))]
fn app_data_dir() -> Option<PathBuf> {
    mcp_server::daemon::discovery_file_path()?
        .parent()
        .map(std::path::Path::to_path_buf)
}

/// Launch the detached shell helper that removes the Homebrew installation
/// once this process has exited. Ordering matters: `brew services stop` runs
/// first because the service manager (launchd on macOS, systemd on Linux)
/// would otherwise relaunch the app the moment it exits; the formula
/// uninstall and the data-directory cleanup
/// wait for the process to die so no file is in use. Everything after the
/// service stop is best-effort — once the app is gone there is no surface
/// left to report failures to. All values travel as positional arguments;
/// nothing user-controlled is interpolated into the shell script.
#[cfg(all(any(target_os = "macos", target_os = "linux"), not(test)))]
fn spawn_brew_uninstall_helper(brew_program: &str) -> Result<(), String> {
    let data_dir = app_data_dir()
        .map(|dir| dir.to_string_lossy().into_owned())
        .unwrap_or_default();
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(brew_uninstall_script())
        .arg("android-ui-mcp-server-uninstall")
        .arg(std::process::id().to_string())
        .arg(brew_program)
        .arg(FORMULA_FULL_NAME)
        .arg(&data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("failed to spawn the uninstall helper: {error}"))
}

#[cfg(all(not(any(target_os = "macos", target_os = "linux")), not(test)))]
fn spawn_brew_uninstall_helper(_brew_program: &str) -> Result<(), String> {
    Err("Homebrew uninstall is only available on macOS and Linux".to_string())
}

/// The shell script driving the Homebrew uninstall helper. Positional
/// arguments: `$1` pid to wait for, `$2` brew program, `$3` formula name,
/// `$4` data directory to remove (possibly empty).
#[cfg(any(target_os = "macos", target_os = "linux", test))]
const fn brew_uninstall_script() -> &'static str {
    "\"$2\" services stop \"$3\" >/dev/null 2>&1; \
     while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; \
     \"$2\" uninstall \"$3\" >/dev/null 2>&1; \
     if [ -n \"$4\" ]; then rm -rf \"$4\"; fi"
}

/// Build the detached helper script removing the Scoop installation.
/// Sequence: wait for this process to exit (capped — PID reuse must never
/// stall the helper forever), uninstall the package through scoop's
/// entry-point script, then drop the per-user data directory.
#[cfg(any(target_os = "windows", test))]
fn build_scoop_uninstall_script(scoop: &ScoopContext, pid: u32, data_dir: &str) -> String {
    let scoop_ps1 = ps_single_quoted(&scoop.scoop_ps1().to_string_lossy());
    let global_flag = if scoop.global { " --global" } else { "" };
    let uninstall_line = format!("& {scoop_ps1} uninstall {FORMULA_TOKEN}{global_flag} *> $null");
    let data_dir_line = if data_dir.is_empty() {
        String::new()
    } else {
        format!(
            "
Remove-Item -LiteralPath {} -Recurse -Force -ErrorAction SilentlyContinue",
            ps_single_quoted(data_dir)
        )
    };
    format!(
        "$ErrorActionPreference = 'SilentlyContinue'
         $pidToWait = {pid}
         $waited = 0
         while ((Get-Process -Id $pidToWait) -and ($waited -lt 240)) {{ Start-Sleep -Milliseconds 250; $waited++ }}
         Get-Process -Name 'android-mcp-proxy' | Stop-Process -Force
         Start-Sleep -Milliseconds 500
         try {{ {uninstall_line} }} catch {{ }}{data_dir_line}
"
    )
}

/// Launch the detached PowerShell helper that removes the Scoop installation
/// once this process has exited — same transport and window suppression as
/// the update helper.
#[cfg(all(target_os = "windows", not(test)))]
fn spawn_scoop_uninstall_helper(scoop: &ScoopContext) -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let data_dir = app_data_dir()
        .map(|dir| dir.to_string_lossy().into_owned())
        .unwrap_or_default();
    let script = build_scoop_uninstall_script(scoop, std::process::id(), &data_dir);
    let encoded = encode_powershell_command(&script);
    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-EncodedCommand",
            &encoded,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("failed to spawn the uninstall helper: {error}"))
}

#[cfg(all(not(target_os = "windows"), not(test)))]
fn spawn_scoop_uninstall_helper(_scoop: &ScoopContext) -> Result<(), String> {
    Err("Scoop uninstall is only available on Windows".to_string())
}

/// Command spec refreshing Scoop itself and every registered bucket. Scoop is
/// invoked through its entry-point script with the system Windows PowerShell —
/// always present on Windows 10/11 and the baseline Scoop supports — so the
/// shim layout and PATH do not matter. `-ExecutionPolicy Bypass` is scoped to
/// this invocation and does not mutate the user's policy.
fn scoop_refresh_spec(scoop: &ScoopContext) -> UpdateCommandSpec {
    scoop_command_spec(scoop, &["update"])
}

fn scoop_command_spec(scoop: &ScoopContext, trailing_args: &[&str]) -> UpdateCommandSpec {
    let mut args = vec![
        "-NoProfile".to_string(),
        "-ExecutionPolicy".to_string(),
        "Bypass".to_string(),
        "-File".to_string(),
        scoop.scoop_ps1().to_string_lossy().into_owned(),
    ];
    args.extend(trailing_args.iter().map(|arg| (*arg).to_string()));
    // Bucket refreshes shell out to git, which Scoop users typically have as
    // a shim; make the shims directory visible even when the GUI process was
    // launched with a minimal PATH.
    let inherited_path = std::env::var("PATH").unwrap_or_default();
    UpdateCommandSpec {
        program: "powershell.exe".to_string(),
        args,
        env: vec![(
            "PATH".to_string(),
            format!("{};{inherited_path}", scoop.shims_dir().to_string_lossy()),
        )],
    }
}

/// Dotted numeric version comparison: `candidate` is newer when its first
/// differing segment compares greater — numerically when both segments parse
/// as integers, lexically otherwise. Missing segments are treated as zero,
/// which is sufficient for the `X.Y.Z` versions this project publishes.
fn is_newer_version(candidate: &str, current: &str) -> bool {
    let candidate_parts: Vec<&str> = candidate.split('.').collect();
    let current_parts: Vec<&str> = current.split('.').collect();
    for index in 0..candidate_parts.len().max(current_parts.len()) {
        let left = candidate_parts.get(index).copied().unwrap_or("0");
        let right = current_parts.get(index).copied().unwrap_or("0");
        let ordering = match (left.parse::<u64>(), right.parse::<u64>()) {
            (Ok(left_num), Ok(right_num)) => left_num.cmp(&right_num),
            _ => left.cmp(right),
        };
        match ordering {
            std::cmp::Ordering::Greater => return true,
            std::cmp::Ordering::Less => return false,
            std::cmp::Ordering::Equal => {}
        }
    }
    false
}

#[derive(Debug, serde::Deserialize)]
struct ScoopManifest {
    version: Option<String>,
}

fn parse_scoop_manifest_version(input: &str) -> Option<String> {
    serde_json::from_str::<ScoopManifest>(input)
        .ok()
        .and_then(|manifest| manifest.version)
        .filter(|version| !version.is_empty())
}

/// Scan every registered bucket for the app manifest and return the newest
/// version offered. Unreadable buckets and malformed manifests are skipped —
/// Scoop itself is the source of truth at install time, the scan only decides
/// whether updating is worthwhile.
fn scan_scoop_manifest_version(buckets_dir: &Path) -> Result<Option<String>, String> {
    let entries = std::fs::read_dir(buckets_dir).map_err(|error| {
        format!(
            "cannot read the Scoop buckets directory {}: {error}",
            buckets_dir.display()
        )
    })?;
    // `flatten()` silently drops directory entries that error mid-iteration —
    // a partially readable buckets directory must not break the update check.
    let mut entries = entries.flatten().collect::<Vec<_>>();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    let mut newest: Option<String> = None;
    for entry in entries {
        let manifest_path = entry
            .path()
            .join("bucket")
            .join(format!("{FORMULA_TOKEN}.json"));
        let Ok(text) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Some(version) = parse_scoop_manifest_version(&text) else {
            continue;
        };
        let replace = newest
            .as_ref()
            .is_none_or(|current| is_newer_version(&version, current));
        if replace {
            newest = Some(version);
        }
    }
    Ok(newest)
}

/// Derive the Scoop installation layout from the running executable path.
/// Matches both versioned (`apps/<app>/<version>/`) and junction
/// (`apps/<app>/current/`) shapes at any root depth, so custom `SCOOP`
/// locations are covered. Global installs land under `ProgramData` and need
/// the `--global` flag at update time. Comparison is ASCII case-insensitive
/// because Windows paths are.
fn scoop_context_for_exe(exe: &Path) -> Option<ScoopContext> {
    let original = exe.to_string_lossy();
    let normalized = original.replace('\\', "/").to_ascii_lowercase();
    let marker = format!("/apps/{FORMULA_TOKEN}/");
    let marker_start = normalized.find(&marker)?;
    let mut context = ScoopContext {
        root: PathBuf::from(&original[..marker_start]),
        global: false,
    };
    context.global = context
        .root
        .to_string_lossy()
        .to_ascii_lowercase()
        .contains("programdata");
    Some(context)
}

/// PowerShell single-quoted literal: the only escapable character is the
/// quote itself, doubled.
#[cfg(any(target_os = "windows", test))]
fn ps_single_quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

#[cfg(any(target_os = "windows", test))]
/// Build the detached helper script performing the staged Scoop upgrade.
/// Sequence: wait for this process to exit, kill lingering proxy processes
/// (Scoop's running-process detection scans the whole app directory, and
/// clients may hold a proxy alive past the host's death), run the upgrade,
/// then relaunch through the stable `current` junction regardless of outcome
/// so the user is never left without the app. Success is verified by probing
/// the versioned install directory rather than parsing Scoop output. The
/// result file lets the next startup report a failed upgrade.
fn build_scoop_update_script(
    scoop: &ScoopContext,
    result_file: &Path,
    target_version: &str,
    pid: u32,
) -> String {
    let app_dir = scoop.app_dir();
    let global_flag = if scoop.global { " --global" } else { "" };
    let scoop_ps1 = ps_single_quoted(&scoop.scoop_ps1().to_string_lossy());
    let result_path = ps_single_quoted(&result_file.to_string_lossy());
    let target_exe = ps_single_quoted(
        &windows_join(&app_dir, &[target_version, "android-ui-mcp-server.exe"]).to_string_lossy(),
    );
    let relaunch_exe = ps_single_quoted(
        &windows_join(&app_dir, &["current", "android-ui-mcp-server.exe"]).to_string_lossy(),
    );
    let target = ps_single_quoted(target_version);
    format!(
        "$ErrorActionPreference = 'SilentlyContinue'\n\
         $waited = 0\n\
         while ((Get-Process -Id {pid}) -and ($waited -lt 240)) {{ Start-Sleep -Milliseconds 250; $waited++ }}\n\
         Get-Process -Name 'android-mcp-proxy' | Stop-Process -Force\n\
         Start-Sleep -Milliseconds 500\n\
         $log = & {scoop_ps1} update {FORMULA_TOKEN}{global_flag} *>&1 | Out-String\n\
         $success = Test-Path {target_exe}\n\
         if ($log.Length -gt {POWERSHELL_LOG_TAIL_CHARS}) {{ $log = $log.Substring($log.Length - {POWERSHELL_LOG_TAIL_CHARS}) }}\n\
         $result = [ordered]@{{ targetVersion = {target}; success = $success; log = $log }}\n\
         $json = $result | ConvertTo-Json -Compress\n\
         New-Item -ItemType Directory -Force -Path (Split-Path {result_path}) | Out-Null\n\
         [System.IO.File]::WriteAllText({result_path}, $json)\n\
         Start-Process -FilePath {relaunch_exe}\n"
    )
}

/// Encode the helper script for `-EncodedCommand` (UTF-16LE base64), which
/// keeps every quoting concern inside a single opaque argument.
#[cfg(any(target_os = "windows", test))]
fn encode_powershell_command(script: &str) -> String {
    use base64::Engine as _;
    let utf16le: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64::engine::general_purpose::STANDARD.encode(utf16le)
}

/// Outcome of one staged Scoop upgrade attempt, written by the helper before
/// relaunching and consumed once by the next startup.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScoopUpdateResult {
    target_version: String,
    success: bool,
    #[serde(default)]
    log: String,
}

fn parse_scoop_update_result(input: &str) -> Option<ScoopUpdateResult> {
    serde_json::from_str::<ScoopUpdateResult>(input.trim_start_matches('\u{feff}'))
        .ok()
        .filter(|result| !result.target_version.is_empty())
}

/// Read and remove the staged-update result file. Malformed content is
/// treated as absent — the file is a best-effort feedback channel, never a
/// reason to block startup.
fn consume_update_result_file(path: &Path) -> Option<ScoopUpdateResult> {
    let text = std::fs::read_to_string(path).ok()?;
    let _ = std::fs::remove_file(path);
    parse_scoop_update_result(&text)
}

/// Result file location next to the MCP discovery metadata, reusing the
/// per-user directory shared with `android-mcp-proxy`.
fn update_result_file_path() -> Option<PathBuf> {
    mcp_server::daemon::discovery_file_path()?
        .parent()
        .map(|dir| dir.join(UPDATE_RESULT_FILE_NAME))
}

/// Detect the update transport from the running executable location.
#[cfg(not(test))]
fn detect_transport_config() -> Option<TransportConfig> {
    if cfg!(any(target_os = "macos", target_os = "linux")) && is_homebrew_managed_install() {
        return Some(TransportConfig::Homebrew {
            brew_program: detect_brew_program(),
        });
    }
    if cfg!(target_os = "windows")
        && let Some(scoop) = std::env::current_exe()
            .ok()
            .and_then(|exe| scoop_context_for_exe(&exe))
    {
        return Some(TransportConfig::Scoop(scoop));
    }
    None
}

/// Launch the detached PowerShell helper that upgrades the Scoop installation
/// once this process has exited. `CREATE_NO_WINDOW` keeps the console host
/// from flashing a window for the GUI-launched helper.
#[cfg(all(target_os = "windows", not(test)))]
fn spawn_scoop_restart_helper(
    scoop: &ScoopContext,
    result_file: &Path,
    target_version: &str,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = build_scoop_update_script(scoop, result_file, target_version, std::process::id());
    let encoded = encode_powershell_command(&script);
    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-EncodedCommand",
        ])
        .arg(&encoded)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("failed to spawn the Scoop update helper: {error}"))
}

#[cfg(all(not(target_os = "windows"), not(test)))]
fn spawn_scoop_restart_helper(
    _scoop: &ScoopContext,
    _result_file: &Path,
    _target_version: &str,
) -> Result<(), String> {
    Err("the Scoop update transport only exists on Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct ScriptedRunner {
        calls: Mutex<Vec<UpdateCommandSpec>>,
        responses: Mutex<VecDeque<Result<UpdateCommandOutput, String>>>,
    }

    impl ScriptedRunner {
        fn new(responses: Vec<Result<UpdateCommandOutput, String>>) -> Arc<Self> {
            Arc::new(Self {
                calls: Mutex::new(Vec::new()),
                responses: Mutex::new(VecDeque::from(responses)),
            })
        }

        fn extend(&self, responses: Vec<Result<UpdateCommandOutput, String>>) {
            self.responses.lock().unwrap().extend(responses);
        }

        fn calls(&self) -> Vec<UpdateCommandSpec> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl UpdateCommandRunner for ScriptedRunner {
        fn run(&self, spec: &UpdateCommandSpec) -> Result<UpdateCommandOutput, String> {
            self.calls.lock().unwrap().push(spec.clone());
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .expect("scripted updater response missing")
        }
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "test helper values are inserted into a queue of Result responses"
    )]
    fn output(exit_code: i32, stdout: &str, stderr: &str) -> Result<UpdateCommandOutput, String> {
        Ok(UpdateCommandOutput {
            exit_code: Some(exit_code),
            stdout: stdout.to_string(),
            stderr: stderr.to_string(),
        })
    }

    fn success() -> Result<UpdateCommandOutput, String> {
        output(0, "", "")
    }

    const TEST_TAP_REPOSITORY: &str = "/opt/homebrew/Library/Taps/b2bc-devkit/homebrew-tap";

    fn tap_repository() -> Result<UpdateCommandOutput, String> {
        output(0, &format!("{TEST_TAP_REPOSITORY}\n"), "")
    }

    fn git_lock_failure() -> Result<UpdateCommandOutput, String> {
        output(
            1,
            "",
            "fatal: unable to create '/tmp/homebrew-tap/.git/index.lock': File exists",
        )
    }

    #[derive(Clone, Copy)]
    enum TestCaskFreshness {
        Current,
        Outdated,
    }

    impl TestCaskFreshness {
        fn is_outdated(self) -> bool {
            matches!(self, Self::Outdated)
        }
    }

    fn formula_info(
        installed_version: &str,
        current_version: &str,
        outdated: TestCaskFreshness,
    ) -> Result<UpdateCommandOutput, String> {
        output(
            0,
            &serde_json::json!({
                "formulae": [{
                    "name": FORMULA_TOKEN,
                    "full_name": FORMULA_FULL_NAME,
                    "versions": { "stable": current_version },
                    "installed": [{ "version": installed_version }],
                    "linked_keg": installed_version,
                    "outdated": outdated.is_outdated(),
                }]
            })
            .to_string(),
            "",
        )
    }

    fn test_updater<R: UpdateCommandRunner + 'static>(runner: Arc<R>) -> AppUpdater {
        AppUpdater::for_test(
            runner,
            Arc::new(|_: &str| Ok(())),
            Duration::from_secs(60),
            Duration::ZERO,
        )
    }

    #[test]
    fn parses_homebrew_formula_status() {
        let json = serde_json::json!({
            "formulae": [{
                "name": FORMULA_TOKEN,
                "full_name": FORMULA_FULL_NAME,
                "versions": { "stable": "3.1.0" },
                "installed": [{ "version": "3.0.0" }],
                "linked_keg": "3.0.0",
                "outdated": true,
            }]
        })
        .to_string();
        let status = parse_brew_formula_status(&json).unwrap();
        assert_eq!(
            status,
            BrewPackageStatus {
                installed_version: "3.0.0".to_string(),
                current_version: "3.1.0".to_string(),
                outdated: true,
            }
        );
    }

    #[test]
    fn parses_homebrew_formula_status_by_full_name_and_unlinked_keg() {
        let json = serde_json::json!({
            "formulae": [{
                "name": null,
                "full_name": FORMULA_FULL_NAME,
                "versions": { "stable": "3.1.0" },
                "installed": [{ "version": "3.0.0" }],
                "linked_keg": null,
                "outdated": true,
            }]
        })
        .to_string();

        let status = parse_brew_formula_status(&json).unwrap();

        assert_eq!(status.current_version, "3.1.0");
        assert_eq!(status.installed_version, "3.0.0");
        assert!(status.outdated);
    }

    #[test]
    fn formula_status_parse_errors_are_specific() {
        let invalid = parse_brew_formula_status("not json").unwrap_err();
        assert!(invalid.contains("invalid JSON"), "{invalid}");

        let missing = parse_brew_formula_status(r#"{"formulae":[]}"#).unwrap_err();
        assert!(missing.contains("did not include"), "{missing}");

        let not_installed = parse_brew_formula_status(
            &serde_json::json!({"formulae":[{"name":FORMULA_TOKEN,"versions":{"stable":"3.1.0"},"installed":[],"linked_keg":null,"outdated":true}]}).to_string(),
        )
        .unwrap_err();
        assert!(not_installed.contains("not installed"), "{not_installed}");

        let missing_version = parse_brew_formula_status(
            &serde_json::json!({"formulae":[{"name":FORMULA_TOKEN,"versions":{"stable":""},"installed":[{"version":"3.0.0"}],"linked_keg":"3.0.0","outdated":true}]}).to_string(),
        )
        .unwrap_err();
        assert!(
            missing_version.contains("did not report"),
            "{missing_version}"
        );
    }

    #[test]
    fn recognizes_only_homebrew_managed_executable_locations() {
        assert!(is_homebrew_managed_executable(Path::new(
            "/opt/homebrew/Cellar/android-ui-mcp-server/3.1.0/bin/android-ui-mcp-server"
        )));
        assert!(is_homebrew_managed_executable(Path::new(
            "/opt/homebrew/opt/android-ui-mcp-server/bin/android-ui-mcp-server"
        )));
        assert!(is_homebrew_managed_executable(Path::new(
            "/opt/homebrew/bin/android-ui-mcp-server"
        )));
        assert!(is_homebrew_managed_executable(Path::new(
            "/usr/local/bin/android-ui-mcp-server"
        )));
        // Linuxbrew layout: the Cellar/opt containment is prefix-independent,
        // and the prefix-bin symlink shape is recognized directly.
        assert!(is_homebrew_managed_executable(Path::new(
            "/home/linuxbrew/.linuxbrew/Cellar/android-ui-mcp-server/3.1.0/bin/android-ui-mcp-server"
        )));
        assert!(is_homebrew_managed_executable(Path::new(
            "/home/linuxbrew/.linuxbrew/bin/android-ui-mcp-server"
        )));
        assert!(!is_homebrew_managed_executable(Path::new(
            "/Users/example/Projects/android-ui-mcp-server/target/debug/android-ui-mcp-server"
        )));
    }

    #[test]
    fn command_failure_includes_stderr_tail_and_exit_code() {
        let stderr = (1..=20)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let failure = UpdateCommandOutput {
            exit_code: Some(7),
            stdout: String::new(),
            stderr,
        };
        let message = command_failure("brew test", &failure);
        assert!(message.contains("brew test failed (exit 7)"), "{message}");
        assert!(message.contains("line 20"), "{message}");
        assert!(!message.contains("line 1\n"), "{message}");

        let stdout_failure = UpdateCommandOutput {
            exit_code: None,
            stdout: "stdout detail".to_string(),
            stderr: String::new(),
        };
        let message = command_failure("brew test", &stdout_failure);
        assert!(message.contains("exit signal"), "{message}");
        assert!(message.contains("stdout detail"), "{message}");

        let silent = UpdateCommandOutput {
            exit_code: Some(1),
            stdout: String::new(),
            stderr: String::new(),
        };
        assert_eq!(
            command_failure("brew test", &silent),
            "brew test failed (exit 1)"
        );
    }

    #[tokio::test]
    async fn successful_check_downloads_installs_and_marks_ready() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            success(),
            formula_info("3.0.0", "3.1.0", TestCaskFreshness::Outdated),
            success(),
            formula_info("3.1.0", "3.1.0", TestCaskFreshness::Current),
        ]);
        let updater = test_updater(Arc::clone(&runner));

        let status = updater.check_for_updates().await.unwrap();

        assert_eq!(status.phase, AppUpdatePhase::ReadyToRestart);
        assert_eq!(status.available_version.as_deref(), Some("3.1.0"));
        assert!(status.checked_at_ms.is_some());
        let calls = runner.calls();
        assert_eq!(calls.len(), 5);
        assert_eq!(calls[0].args, vec!["--repository", TAP_NAME]);
        assert_eq!(calls[1].program, "git");
        assert_eq!(
            calls[1].args,
            vec![
                "-C",
                TEST_TAP_REPOSITORY,
                "pull",
                "--ff-only",
                "--quiet",
                "--no-tags",
                "origin",
                TAP_BRANCH,
            ]
        );
        assert!(
            calls[1]
                .env
                .iter()
                .any(|(key, value)| key == "GIT_TERMINAL_PROMPT" && value == "0")
        );
        assert_eq!(calls[2].args, vec!["info", "--json=v2", FORMULA_FULL_NAME]);
        assert_eq!(calls[3].args, vec!["upgrade", FORMULA_FULL_NAME]);
        assert!(
            calls
                .iter()
                .filter(|call| call.program != "git")
                .all(|call| call
                    .env
                    .iter()
                    .any(|(key, value)| key == "HOMEBREW_NO_AUTO_UPDATE" && value == "1")),
            "brew commands must never cascade into global brew update: {calls:?}"
        );
    }

    #[tokio::test]
    async fn up_to_date_check_clears_available_version() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            success(),
            formula_info("3.0.0", "3.0.0", TestCaskFreshness::Current),
        ]);
        let updater = test_updater(runner);

        let status = updater.check_for_updates().await.unwrap();

        assert_eq!(status.phase, AppUpdatePhase::UpToDate);
        assert_eq!(status.available_version, None);
    }

    #[tokio::test]
    async fn tap_repository_failure_is_reported_without_available_version() {
        let runner = ScriptedRunner::new(vec![output(1, "", "tap authentication failed")]);
        let updater = test_updater(runner);

        let error = updater.check_for_updates().await.unwrap_err();
        let status = updater.status();

        assert!(error.contains("tap authentication failed"), "{error}");
        assert_eq!(status.phase, AppUpdatePhase::Error);
        assert_eq!(status.available_version, None);
        assert_eq!(status.message.as_deref(), Some(error.as_str()));
    }

    #[tokio::test]
    async fn empty_tap_repository_path_is_reported() {
        let runner = ScriptedRunner::new(vec![output(0, "\n", "")]);
        let updater = test_updater(runner);

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("returned no path"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
    }

    #[tokio::test]
    async fn tap_pull_failure_is_reported_without_retrying_non_contention() {
        let runner =
            ScriptedRunner::new(vec![tap_repository(), output(1, "", "network unavailable")]);
        let updater = test_updater(Arc::clone(&runner));

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("network unavailable"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
        assert_eq!(runner.calls().len(), 2);
    }

    #[tokio::test]
    async fn tap_pull_contention_is_retried_until_the_git_lock_clears() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            git_lock_failure(),
            success(),
            formula_info("3.0.0", "3.0.0", TestCaskFreshness::Current),
        ]);
        let updater = test_updater(Arc::clone(&runner));

        let status = updater.check_for_updates().await.unwrap();

        assert_eq!(status.phase, AppUpdatePhase::UpToDate);
        let calls = runner.calls();
        assert_eq!(calls.len(), 4);
        assert_eq!(calls[1], calls[2]);
    }

    #[tokio::test]
    async fn persistent_tap_pull_contention_fails_after_bounded_retries() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            git_lock_failure(),
            git_lock_failure(),
            git_lock_failure(),
        ]);
        let updater = test_updater(Arc::clone(&runner));

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("index.lock"), "{error}");
        assert_eq!(runner.calls().len(), 4);
    }

    #[tokio::test]
    async fn failed_install_keeps_version_and_can_be_retried() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            success(),
            formula_info("3.0.0", "3.1.0", TestCaskFreshness::Outdated),
            output(1, "", "upgrade failed"),
            formula_info("3.0.0", "3.1.0", TestCaskFreshness::Outdated),
        ]);
        let updater = test_updater(Arc::clone(&runner));

        let error = updater.check_for_updates().await.unwrap_err();
        assert!(error.contains("upgrade failed"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
        assert_eq!(updater.status().available_version.as_deref(), Some("3.1.0"));

        runner.extend(vec![
            success(),
            formula_info("3.1.0", "3.1.0", TestCaskFreshness::Current),
        ]);
        let status = updater.install_update().await.unwrap();
        assert_eq!(status.phase, AppUpdatePhase::ReadyToRestart);
        assert_eq!(status.available_version.as_deref(), Some("3.1.0"));
    }

    #[tokio::test]
    async fn successful_upgrade_that_does_not_change_version_is_an_error() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            success(),
            formula_info("3.0.0", "3.1.0", TestCaskFreshness::Outdated),
            success(),
            formula_info("3.0.0", "3.1.0", TestCaskFreshness::Outdated),
        ]);
        let updater = test_updater(runner);

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("still at 3.0.0"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
    }

    #[tokio::test]
    async fn failed_install_retry_keeps_error_status_and_version() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            success(),
            formula_info("3.0.0", "3.1.0", TestCaskFreshness::Outdated),
            output(1, "", "first upgrade failed"),
            formula_info("3.0.0", "3.1.0", TestCaskFreshness::Outdated),
        ]);
        let updater = test_updater(Arc::clone(&runner));
        let _first_error = updater.check_for_updates().await.unwrap_err();

        runner.extend(vec![
            output(1, "", "retry upgrade failed"),
            formula_info("3.0.0", "3.1.0", TestCaskFreshness::Outdated),
        ]);
        let error = updater.install_update().await.unwrap_err();

        assert!(error.contains("retry upgrade failed"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
        assert_eq!(updater.status().available_version.as_deref(), Some("3.1.0"));
    }

    #[tokio::test]
    async fn install_update_requires_a_discovered_version() {
        let runner = ScriptedRunner::new(Vec::new());
        let updater = test_updater(runner);

        let error = updater.install_update().await.unwrap_err();

        assert!(error.contains("No discovered update"), "{error}");
    }

    #[test]
    fn restart_requires_ready_status_and_then_invokes_launcher() {
        let runner = ScriptedRunner::new(Vec::new());
        let updater = test_updater(runner);
        let error = updater.restart_to_update().unwrap_err();
        assert!(error.contains("ready"), "{error}");

        let restarts = Arc::new(AtomicUsize::new(0));
        let launcher = {
            let restarts = Arc::clone(&restarts);
            Arc::new(move |_version: &str| {
                restarts.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
        };
        let updater = AppUpdater::ready_for_test(launcher);
        updater.restart_to_update().unwrap();
        assert_eq!(restarts.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn unsupported_updater_rejects_every_action_and_loop_exits() {
        let updater = AppUpdater::unsupported_for_test();
        assert!(
            updater
                .check_for_updates()
                .await
                .unwrap_err()
                .contains("Homebrew")
        );
        assert!(
            updater
                .install_update()
                .await
                .unwrap_err()
                .contains("Homebrew")
        );
        assert!(
            updater
                .restart_to_update()
                .unwrap_err()
                .contains("Homebrew")
        );
        updater.run_auto_update_loop(CancellationToken::new()).await;
        assert_eq!(updater.status().phase, AppUpdatePhase::Unsupported);
    }

    #[test]
    fn only_one_update_operation_can_run_at_a_time() {
        let runner = ScriptedRunner::new(Vec::new());
        let updater = test_updater(runner);
        let operation = updater.try_begin_operation().unwrap();
        assert!(updater.try_begin_operation().is_none());
        drop(operation);
        assert!(updater.try_begin_operation().is_some());
    }

    #[tokio::test]
    async fn auto_update_loop_checks_and_stops_on_cancellation() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            success(),
            formula_info("3.0.0", "3.0.0", TestCaskFreshness::Current),
        ]);
        let updater = test_updater(runner);
        let cancel = CancellationToken::new();
        let task = {
            let updater = updater.clone();
            let cancel = cancel.clone();
            tokio::spawn(async move { updater.run_auto_update_loop(cancel).await })
        };

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while updater.status().phase != AppUpdatePhase::UpToDate {
            assert!(
                std::time::Instant::now() < deadline,
                "automatic check did not finish"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        cancel.cancel();
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn overlapping_checks_return_the_in_progress_status() {
        let runner = ScriptedRunner::new(Vec::new());
        let updater = test_updater(runner);
        let operation = updater.try_begin_operation().unwrap();

        let status = updater.check_for_updates().await.unwrap();

        assert_eq!(status.phase, AppUpdatePhase::Unchecked);
        drop(operation);
    }

    #[tokio::test]
    async fn overlapping_install_retry_returns_the_in_progress_status() {
        let runner = ScriptedRunner::new(Vec::new());
        let updater = test_updater(runner);
        updater.mark_installing("3.1.0".to_string());
        let operation = updater.try_begin_operation().unwrap();

        let status = updater.install_update().await.unwrap();

        assert_eq!(status.phase, AppUpdatePhase::Installing);
        assert_eq!(status.available_version.as_deref(), Some("3.1.0"));
        drop(operation);
    }

    #[tokio::test]
    async fn brew_info_failure_during_check_is_reported() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            success(),
            output(1, "", "info failed"),
        ]);
        let updater = test_updater(runner);

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("brew info failed"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
    }

    #[tokio::test]
    async fn brew_info_failure_during_install_verification_is_reported() {
        let runner = ScriptedRunner::new(vec![
            tap_repository(),
            success(),
            formula_info("3.0.0", "3.1.0", TestCaskFreshness::Outdated),
            success(),
            output(1, "", "verification failed"),
        ]);
        let updater = test_updater(runner);

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("verification failed"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
    }

    struct PanicRunner;

    impl UpdateCommandRunner for PanicRunner {
        #[expect(
            clippy::panic_in_result_fn,
            reason = "the panic is the behavior under test: spawn_blocking must convert it to JoinError"
        )]
        fn run(&self, _spec: &UpdateCommandSpec) -> Result<UpdateCommandOutput, String> {
            panic!("panic-runner intentional test panic");
        }
    }

    #[tokio::test]
    async fn panicking_command_worker_becomes_an_update_error() {
        let updater = test_updater(Arc::new(PanicRunner));

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("update command worker failed"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
    }

    #[tokio::test]
    async fn auto_update_loop_logs_check_failure_and_continues_waiting() {
        log::set_max_level(log::LevelFilter::Trace);
        let runner = ScriptedRunner::new(vec![output(1, "", "automatic tap refresh failed")]);
        let updater = test_updater(runner);
        let cancel = CancellationToken::new();
        let task = {
            let updater = updater.clone();
            let cancel = cancel.clone();
            tokio::spawn(async move { updater.run_auto_update_loop(cancel).await })
        };

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while updater.status().phase != AppUpdatePhase::Error {
            assert!(
                std::time::Instant::now() < deadline,
                "automatic failure did not finish"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        cancel.cancel();
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn auto_update_loop_can_be_cancelled_during_initial_delay() {
        let runner = ScriptedRunner::new(Vec::new());
        let updater = AppUpdater::for_test(
            runner,
            Arc::new(|_: &str| Ok(())),
            Duration::from_secs(60),
            Duration::from_secs(60),
        );
        let cancel = CancellationToken::new();
        cancel.cancel();

        tokio::time::timeout(Duration::from_secs(1), updater.run_auto_update_loop(cancel))
            .await
            .unwrap();
        assert_eq!(updater.status().phase, AppUpdatePhase::Unchecked);
    }

    #[test]
    fn process_runner_captures_output_and_spawn_errors() {
        let runner = ProcessCommandRunner;
        #[cfg(not(windows))]
        let spec = UpdateCommandSpec {
            program: "/bin/sh".to_string(),
            args: vec![
                "-c".to_string(),
                "printf stdout-detail; printf stderr-detail >&2; exit 3".to_string(),
            ],
            env: Vec::new(),
        };
        #[cfg(windows)]
        let spec = UpdateCommandSpec {
            program: "cmd.exe".to_string(),
            args: vec![
                "/C".to_string(),
                "echo stdout-detail & echo stderr-detail >&2 & exit /b 3".to_string(),
            ],
            env: Vec::new(),
        };
        let output = runner.run(&spec).unwrap();
        assert_eq!(output.exit_code, Some(3));
        assert!(output.stdout.contains("stdout-detail"), "{output:?}");
        assert!(output.stderr.contains("stderr-detail"), "{output:?}");
        assert!(!output.succeeded());

        let error = runner
            .run(&UpdateCommandSpec {
                program: "definitely-not-an-updater-command".to_string(),
                args: Vec::new(),
                env: Vec::new(),
            })
            .unwrap_err();
        assert!(error.contains("failed to start"), "{error}");
    }

    #[test]
    fn debug_output_contains_status_without_exposing_runner_details() {
        let runner = ScriptedRunner::new(Vec::new());
        let updater = test_updater(runner);
        let debug = format!("{updater:?}");
        assert!(debug.contains("AppUpdater"), "{debug}");
        assert!(debug.contains("Unchecked"), "{debug}");
    }

    #[test]
    fn is_newer_version_compares_dotted_segments() {
        assert!(is_newer_version("3.2.2", "3.2.1"));
        assert!(is_newer_version("3.3.0", "3.2.9"));
        assert!(is_newer_version("4.0.0", "3.99.99"));
        assert!(is_newer_version("3.2.1", "3.2"));
        assert!(!is_newer_version("3.2.1", "3.2.1"));
        assert!(!is_newer_version("3.2.0", "3.2.1"));
        assert!(!is_newer_version("3.2", "3.2.1"));
        assert!(!is_newer_version("3.2", "3.2.0"));
        assert!(!is_newer_version("3.2.0", "3.2"));
        // Numeric comparison must not order lexically: 10 sorts after 9.
        assert!(is_newer_version("3.10.0", "3.9.9"));
        // Non-numeric suffixes fall back to lexical comparison.
        assert!(is_newer_version("3.2.beta", "3.2.alpha"));
        assert!(!is_newer_version("3.2.alpha", "3.2.beta"));
    }

    #[test]
    fn parses_scoop_manifest_versions() {
        assert_eq!(
            parse_scoop_manifest_version(r#"{"version": "3.2.1", "license": "GPL-3.0-or-later"}"#),
            Some("3.2.1".to_string())
        );
        assert_eq!(parse_scoop_manifest_version(r#"{"license": "MIT"}"#), None);
        assert_eq!(parse_scoop_manifest_version(r#"{"version": ""}"#), None);
        assert_eq!(parse_scoop_manifest_version("not json"), None);
    }

    fn write_scoop_manifest(root: &Path, bucket: &str, version: &str) {
        let dir = root.join("buckets").join(bucket).join("bucket");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(format!("{FORMULA_TOKEN}.json")),
            format!(r#"{{"version": "{version}"}}"#),
        )
        .unwrap();
    }

    #[test]
    fn scan_scoop_manifest_version_finds_newest_across_buckets() {
        let temp = tempfile::tempdir().unwrap();
        write_scoop_manifest(temp.path(), "a-newer", "3.2.1");
        write_scoop_manifest(temp.path(), "z-older", "3.2.0");
        assert_eq!(
            scan_scoop_manifest_version(&temp.path().join("buckets")).unwrap(),
            Some("3.2.1".to_string())
        );
    }

    #[test]
    fn scan_scoop_manifest_version_skips_incomplete_buckets() {
        let temp = tempfile::tempdir();
        let temp = temp.unwrap();
        // A bucket without the app manifest, one with malformed JSON and one
        // unrelated file in the buckets directory are all skipped.
        std::fs::create_dir_all(temp.path().join("buckets").join("main").join("bucket")).unwrap();
        let broken = temp.path().join("buckets").join("broken").join("bucket");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join(format!("{FORMULA_TOKEN}.json")), "not json").unwrap();
        std::fs::write(temp.path().join("buckets").join("stray-file"), "x").unwrap();
        assert_eq!(
            scan_scoop_manifest_version(&temp.path().join("buckets")).unwrap(),
            None
        );
        write_scoop_manifest(temp.path(), "b2bc", "3.2.1");
        assert_eq!(
            scan_scoop_manifest_version(&temp.path().join("buckets")).unwrap(),
            Some("3.2.1".to_string())
        );
    }

    #[test]
    fn scan_scoop_manifest_version_reports_missing_buckets_dir() {
        let temp = tempfile::tempdir().unwrap();
        let error = scan_scoop_manifest_version(&temp.path().join("does-not-exist")).unwrap_err();
        assert!(
            error.contains("cannot read the Scoop buckets directory"),
            "{error}"
        );
    }

    #[test]
    fn scoop_context_detects_versioned_junction_and_custom_roots() {
        let versioned = scoop_context_for_exe(Path::new(
            r"C:\Users\dev\scoop\apps\android-ui-mcp-server\3.2.1\android-ui-mcp-server.exe",
        ))
        .unwrap();
        assert_eq!(versioned.root, PathBuf::from(r"C:\Users\dev\scoop"));
        assert!(!versioned.global);

        let junction = scoop_context_for_exe(Path::new(
            r"C:\Users\dev\scoop\apps\android-ui-mcp-server\current\android-ui-mcp-server.exe",
        ))
        .unwrap();
        assert_eq!(junction.root, PathBuf::from(r"C:\Users\dev\scoop"));

        // Custom SCOOP locations have no `\scoop\` component; the app marker
        // is what matters. Windows paths compare ASCII case-insensitively.
        let custom = scoop_context_for_exe(Path::new(
            r"D:\Tools\ScoopCustom\APPS\ANDROID-UI-MCP-SERVER\3.2.1\android-ui-mcp-server.exe",
        ));
        assert!(custom.is_some());

        let global = scoop_context_for_exe(Path::new(
            r"C:\ProgramData\scoop\apps\android-ui-mcp-server\3.2.1\android-ui-mcp-server.exe",
        ))
        .unwrap();
        assert!(global.global);

        assert!(
            scoop_context_for_exe(Path::new(
                r"C:\Users\dev\Downloads\android-ui-mcp-server.exe"
            ))
            .is_none()
        );
        assert!(scoop_context_for_exe(Path::new("/usr/local/bin/android-ui-mcp-server")).is_none());
    }

    #[test]
    fn scoop_context_derives_installation_layout() {
        let scoop = ScoopContext {
            root: PathBuf::from(r"C:\Users\dev\scoop"),
            global: false,
        };
        // PowerShell-facing paths always use Windows separators so generated
        // commands are host-independent; the buckets directory is read
        // through `std::fs` and keeps host-native joining.
        assert_eq!(
            scoop.scoop_ps1(),
            PathBuf::from(r"C:\Users\dev\scoop\apps\scoop\current\bin\scoop.ps1")
        );
        assert_eq!(
            scoop.buckets_dir(),
            PathBuf::from(r"C:\Users\dev\scoop").join("buckets")
        );
        assert_eq!(
            scoop.app_dir(),
            PathBuf::from(format!(r"C:\Users\dev\scoop\apps\{FORMULA_TOKEN}"))
        );
        assert_eq!(
            scoop.shims_dir(),
            PathBuf::from(r"C:\Users\dev\scoop\shims")
        );
    }

    #[test]
    fn scoop_refresh_command_invokes_entrypoint_script_with_shims_on_path() {
        let scoop = ScoopContext {
            root: PathBuf::from(r"C:\Users\dev\scoop"),
            global: false,
        };
        let spec = scoop_refresh_spec(&scoop);
        assert_eq!(spec.program, "powershell.exe");
        assert_eq!(spec.args[0], "-NoProfile");
        assert_eq!(spec.args[1], "-ExecutionPolicy");
        assert_eq!(spec.args[2], "Bypass");
        assert_eq!(spec.args[3], "-File");
        assert!(spec.args[4].ends_with("scoop.ps1"), "{:?}", spec.args);
        assert_eq!(spec.args[5], "update");
        let path = spec
            .env
            .iter()
            .find(|(key, _)| key == "PATH")
            .map(|(_, value)| value.clone())
            .unwrap();
        assert!(path.contains("shims"), "{path}");
    }

    #[test]
    fn scoop_update_script_waits_kills_proxies_upgrades_and_relaunches() {
        let scoop = ScoopContext {
            root: PathBuf::from(r"C:\Users\dev\scoop"),
            global: false,
        };
        let script = build_scoop_update_script(
            &scoop,
            Path::new(r"C:\Users\dev\AppData\Local\AndroidMCPServer\update-result.json"),
            "3.2.2",
            4242,
        );
        assert!(script.contains("Get-Process -Id 4242"), "{script}");
        assert!(script.contains("Stop-Process -Force"), "{script}");
        assert!(
            script.contains("update android-ui-mcp-server *>&1"),
            "{script}"
        );
        assert!(!script.contains("--global"), "{script}");
        assert!(script.contains("targetVersion = '3.2.2'"), "{script}");
        assert!(script.contains("update-result.json"), "{script}");
        assert!(
            script.contains(r"apps\android-ui-mcp-server\current\android-ui-mcp-server.exe'"),
            "{script}"
        );
        assert!(script.contains("scoop.ps1"), "{script}");

        let global_scoop = ScoopContext {
            root: PathBuf::from(r"C:\ProgramData\scoop"),
            global: true,
        };
        let global_script = build_scoop_update_script(
            &global_scoop,
            Path::new(r"C:\Users\dev\AppData\Local\AndroidMCPServer\update-result.json"),
            "3.2.2",
            4242,
        );
        assert!(global_script.contains("--global"), "{global_script}");
    }

    #[test]
    fn scoop_update_script_escapes_single_quotes_in_paths() {
        let scoop = ScoopContext {
            root: PathBuf::from("C:\\Users\\dev'ops\\scoop"),
            global: false,
        };
        let script =
            build_scoop_update_script(&scoop, Path::new(r"C:\temp\update-result.json"), "3.2.2", 1);
        assert!(script.contains("dev''ops"), "{script}");
    }

    #[test]
    fn encoded_powershell_command_roundtrips_utf16le() {
        use base64::Engine as _;
        let script = "Write-Host 'héllo'";
        let encoded = encode_powershell_command(script);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap();
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|chunk| u16::from_le_bytes(*chunk))
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), script);
    }

    #[test]
    fn parses_scoop_update_results() {
        let success = parse_scoop_update_result(
            r#"{"targetVersion":"3.2.2","success":true,"log":"updated"}"#,
        )
        .unwrap();
        assert!(success.success);
        assert_eq!(success.target_version, "3.2.2");
        assert_eq!(success.log, "updated");

        // The log field defaults to empty when absent; malformed JSON and
        // empty target versions are rejected.
        let minimal = parse_scoop_update_result(r#"{"targetVersion":"3.2.2","success":false}"#);
        assert!(minimal.is_some());
        assert!(parse_scoop_update_result("not json").is_none());
        assert!(parse_scoop_update_result(r#"{"targetVersion":"","success":false}"#).is_none());
    }

    #[test]
    fn consume_update_result_file_reads_and_deletes() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(UPDATE_RESULT_FILE_NAME);
        assert!(consume_update_result_file(&path).is_none());

        std::fs::write(
            &path,
            r#"{"targetVersion":"3.2.2","success":false,"log":"boom"}"#,
        )
        .unwrap();
        let result = consume_update_result_file(&path).unwrap();
        assert!(!result.success);
        assert_eq!(result.log, "boom");
        assert!(!path.exists(), "result file must be single-shot");

        // Malformed content is ignored but still cleaned up.
        std::fs::write(&path, "garbage").unwrap();
        assert!(consume_update_result_file(&path).is_none());
        assert!(!path.exists());
    }

    #[test]
    fn update_result_file_path_sits_next_to_discovery_metadata() {
        // The test environment always has HOME/LOCALAPPDATA set, so the path
        // is never None in practice — assert it rather than silently skipping.
        let path = update_result_file_path().expect("per-user data directory");
        assert_eq!(
            path.file_name().unwrap(),
            std::ffi::OsStr::new(UPDATE_RESULT_FILE_NAME)
        );
    }

    fn test_scoop_updater<R: UpdateCommandRunner + 'static>(
        runner: Arc<R>,
        scoop_root: PathBuf,
    ) -> AppUpdater {
        AppUpdater::for_test_scoop(runner, Arc::new(|_: &str| Ok(())), scoop_root)
    }

    #[tokio::test]
    async fn scoop_check_marks_ready_without_background_install() {
        let temp = tempfile::tempdir().unwrap();
        write_scoop_manifest(temp.path(), "b2bc", "999.0.0");
        let runner = ScriptedRunner::new(vec![success()]);
        let updater = test_scoop_updater(Arc::clone(&runner), temp.path().to_path_buf());

        let status = updater.check_for_updates().await.unwrap();

        assert_eq!(status.phase, AppUpdatePhase::ReadyToRestart);
        assert_eq!(status.available_version.as_deref(), Some("999.0.0"));
        assert_eq!(
            status.package_manager.as_deref(),
            Some(PACKAGE_MANAGER_SCOOP)
        );
        // Exactly one command — the bucket refresh. No install commands run
        // in the background; everything is staged into the restart helper.
        let calls = runner.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].program, "powershell.exe");
        assert!(calls[0].args.contains(&"update".to_string()));
    }

    #[tokio::test]
    async fn scoop_check_reports_up_to_date_for_same_or_older_versions() {
        let temp = tempfile::tempdir().unwrap();
        write_scoop_manifest(temp.path(), "b2bc", env!("CARGO_PKG_VERSION"));
        let runner = ScriptedRunner::new(vec![success()]);
        let updater = test_scoop_updater(runner, temp.path().to_path_buf());

        let status = updater.check_for_updates().await.unwrap();

        assert_eq!(status.phase, AppUpdatePhase::UpToDate);
        assert_eq!(status.available_version, None);
    }

    #[tokio::test]
    async fn scoop_check_refresh_failure_is_reported() {
        let temp = tempfile::tempdir().unwrap();
        write_scoop_manifest(temp.path(), "b2bc", "999.0.0");
        let runner = ScriptedRunner::new(vec![output(1, "", "git pull failed")]);
        let updater = test_scoop_updater(runner, temp.path().to_path_buf());

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("git pull failed"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
    }

    #[tokio::test]
    async fn scoop_check_without_bucket_manifest_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("buckets")).unwrap();
        let runner = ScriptedRunner::new(vec![success()]);
        let updater = test_scoop_updater(runner, temp.path().to_path_buf());

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("no Scoop bucket provides"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
    }

    #[tokio::test]
    async fn scoop_install_update_is_a_noop() {
        let runner = ScriptedRunner::new(Vec::new());
        let updater = test_scoop_updater(Arc::clone(&runner), PathBuf::from("unused"));

        let status = updater.install_update().await.unwrap();

        assert_eq!(status.phase, AppUpdatePhase::Unchecked);
        assert!(
            runner.calls().is_empty(),
            "no commands may run for scoop installs"
        );
    }

    #[tokio::test]
    async fn fetch_available_version_without_transport_is_defensively_unsupported() {
        // `ensure_supported` keeps this unreachable through the public API;
        // the arm exists because the transport is optional in the type.
        let updater = AppUpdater::unsupported_for_test();

        let error = updater.fetch_available_version().await.unwrap_err();

        assert!(error.contains("not supported"), "{error}");
    }

    #[test]
    fn brew_spec_falls_back_to_plain_brew_without_homebrew_transport() {
        // The brew flow only ever runs under the Homebrew transport; the
        // fallback keeps the command well-formed if that invariant breaks.
        let updater = test_scoop_updater(ScriptedRunner::new(Vec::new()), PathBuf::from("unused"));

        let spec = updater.brew_spec(BrewCommand::Info);

        assert_eq!(spec.program, "brew");
    }

    #[test]
    fn restart_rejects_ready_status_without_version() {
        // `mark_ready_to_restart` always pairs the phase with a version; this
        // exercises the defensive arm by breaking the invariant directly.
        let updater = test_updater(ScriptedRunner::new(Vec::new()));
        {
            let mut state = updater.state.lock().unwrap();
            state.status.phase = AppUpdatePhase::ReadyToRestart;
            state.status.available_version = None;
        }

        let error = updater.restart_to_update().unwrap_err();

        assert!(error.contains("ready"), "{error}");
    }

    #[test]
    fn scoop_restart_passes_target_version_to_launcher() {
        let versions = Arc::new(Mutex::new(Vec::new()));
        let launcher = {
            let versions = Arc::clone(&versions);
            Arc::new(move |version: &str| {
                versions.lock().unwrap().push(version.to_string());
                Ok(())
            })
        };
        let updater = AppUpdater::for_test_scoop(
            ScriptedRunner::new(Vec::new()),
            launcher,
            PathBuf::from("unused"),
        );
        updater.mark_ready_to_restart("3.2.2".to_string());
        updater.restart_to_update().unwrap();
        assert_eq!(versions.lock().unwrap().as_slice(), &["3.2.2".to_string()]);
    }
    #[test]
    fn brew_uninstall_script_stops_service_before_waiting() {
        let script = brew_uninstall_script();
        let stop_pos = script.find("services stop").unwrap();
        let wait_pos = script.find("kill -0").unwrap();
        let uninstall_pos = script.find(" uninstall ").unwrap();
        assert!(
            stop_pos < wait_pos,
            "service stop must precede the wait loop"
        );
        assert!(
            wait_pos < uninstall_pos,
            "uninstall must follow the wait loop"
        );
        assert!(
            script.contains("rm -rf"),
            "data dir cleanup missing: {script}"
        );
    }

    #[test]
    fn brew_uninstall_script_passes_values_positionally() {
        let script = brew_uninstall_script();
        for needle in ["$1", "$2", "$3", "$4"] {
            assert!(script.contains(needle), "{needle} missing: {script}");
        }
    }

    fn scoop_test_context() -> ScoopContext {
        ScoopContext {
            root: PathBuf::from("C:\\Users\\dev\\scoop"),
            global: false,
        }
    }

    #[test]
    fn scoop_uninstall_script_waits_then_uninstalls() {
        let scoop = scoop_test_context();
        let script = build_scoop_uninstall_script(
            &scoop,
            4242,
            "C:\\Users\\dev\\AppData\\Local\\AndroidMCPServer",
        );
        let wait_pos = script.find("Get-Process -Id $pidToWait").unwrap();
        let uninstall_pos = script.find("uninstall android-ui-mcp-server").unwrap();
        assert!(script.contains("$pidToWait = 4242"), "{script}");
        assert!(wait_pos < uninstall_pos, "wait must precede uninstall");
        let kill_pos = script.find("Stop-Process").unwrap();
        assert!(
            wait_pos < kill_pos && kill_pos < uninstall_pos,
            "lingering proxies must die after the wait and before scoop runs"
        );
        assert!(
            !script.contains("--global"),
            "user install must not pass --global: {script}"
        );
        assert!(
            script.contains(
                "Remove-Item -LiteralPath 'C:\\Users\\dev\\AppData\\Local\\AndroidMCPServer'"
            ),
            "data dir cleanup missing: {script}"
        );
    }

    #[test]
    fn scoop_uninstall_script_global_install_passes_global_flag() {
        let mut scoop = scoop_test_context();
        scoop.global = true;
        let script = build_scoop_uninstall_script(&scoop, 1, "");
        assert!(
            script.contains("uninstall android-ui-mcp-server --global"),
            "{script}"
        );
        assert!(
            !script.contains("Remove-Item"),
            "empty data dir must skip cleanup: {script}"
        );
    }

    #[test]
    fn scoop_uninstall_script_escapes_single_quotes() {
        let scoop = scoop_test_context();
        let script = build_scoop_uninstall_script(&scoop, 1, "C:\\it's here");
        assert!(
            script.contains("'C:\\it''s here'"),
            "quote doubling broken: {script}"
        );
    }

    #[test]
    fn uninstall_invokes_the_injected_launcher() {
        let calls = Arc::new(Mutex::new(0u32));
        let updater = {
            let calls = Arc::clone(&calls);
            let mut updater = AppUpdater::for_test(
                ScriptedRunner::new(vec![]),
                Arc::new(|_: &str| Ok(())),
                Duration::from_secs(60),
                Duration::ZERO,
            );
            updater.uninstall_launcher = Arc::new(move || {
                *calls.lock().unwrap() += 1;
                Ok(())
            });
            updater
        };

        updater.uninstall().unwrap();

        assert_eq!(*calls.lock().unwrap(), 1);
    }

    #[test]
    fn uninstall_errors_when_unsupported() {
        let updater = AppUpdater::unsupported_for_test();
        let error = updater.uninstall().unwrap_err();
        assert!(
            error.contains("not supported") || error.contains("Homebrew"),
            "{error}"
        );
    }
}
