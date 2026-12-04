//! Application update orchestration.
//!
//! macOS builds are distributed through the private `b2bc-devkit/homebrew-tap`
//! cask, so Homebrew is the update transport there. Other operating systems are
//! deliberately reported as unsupported until their own package/update channels
//! are implemented.

use serde::Serialize;
use std::fmt;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};
use tokio_util::sync::CancellationToken;

const FORMULA_FULL_NAME: &str = "b2bc-devkit/tap/android-ui-mcp-server";
const FORMULA_TOKEN: &str = "android-ui-mcp-server";
const PACKAGE_MANAGER_HOMEBREW: &str = "homebrew";
#[cfg(not(test))]
const AUTO_UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
#[cfg(not(test))]
const AUTO_UPDATE_INITIAL_DELAY: Duration = Duration::from_secs(15);
const ERROR_OUTPUT_TAIL_LINES: usize = 12;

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
        let output = std::process::Command::new(&spec.program)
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

type RestartLauncher = dyn Fn() -> Result<(), String> + Send + Sync;

#[derive(Debug)]
struct UpdaterState {
    status: AppUpdateStatus,
    operation_in_progress: bool,
}

struct AppUpdaterDeps {
    supported: bool,
    brew_program: String,
    runner: Arc<dyn UpdateCommandRunner>,
    restart_launcher: Arc<RestartLauncher>,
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
    brew_program: String,
    check_interval: Duration,
    initial_check_delay: Duration,
}

impl fmt::Debug for AppUpdater {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AppUpdater")
            .field("status", &self.status())
            .field("brew_program", &self.brew_program)
            .field("check_interval", &self.check_interval)
            .field("initial_check_delay", &self.initial_check_delay)
            .finish_non_exhaustive()
    }
}

impl AppUpdater {
    /// Construct the production updater for this process. In test builds this
    /// intentionally resolves to unsupported so unit tests never mutate the
    /// developer's real Homebrew installation.
    #[cfg(not(test))]
    pub(crate) fn detect() -> Self {
        Self::new(AppUpdaterDeps {
            supported: is_homebrew_managed_install(),
            brew_program: detect_brew_program(),
            runner: Arc::new(ProcessCommandRunner),
            restart_launcher: Arc::new(spawn_macos_restart_helper),
            check_interval: AUTO_UPDATE_CHECK_INTERVAL,
            initial_check_delay: AUTO_UPDATE_INITIAL_DELAY,
        })
    }

    /// Test-build detector — always unsupported, making `AppRuntime::new` safe
    /// even when tests run on a machine where the formula is installed.
    #[cfg(test)]
    pub(crate) fn detect() -> Self {
        Self::unsupported_for_test()
    }

    fn new(deps: AppUpdaterDeps) -> Self {
        let status = if deps.supported {
            AppUpdateStatus {
                phase: AppUpdatePhase::Unchecked,
                current_version: env!("CARGO_PKG_VERSION").to_string(),
                available_version: None,
                package_manager: Some(PACKAGE_MANAGER_HOMEBREW.to_string()),
                message: None,
                checked_at_ms: None,
            }
        } else {
            AppUpdateStatus {
                phase: AppUpdatePhase::Unsupported,
                current_version: env!("CARGO_PKG_VERSION").to_string(),
                available_version: None,
                package_manager: None,
                message: Some(
                    "Automatic updates are available only for the Homebrew installation on macOS."
                        .to_string(),
                ),
                checked_at_ms: None,
            }
        };
        Self {
            state: Arc::new(Mutex::new(UpdaterState {
                status,
                operation_in_progress: false,
            })),
            runner: deps.runner,
            restart_launcher: deps.restart_launcher,
            brew_program: deps.brew_program,
            check_interval: deps.check_interval,
            initial_check_delay: deps.initial_check_delay,
        }
    }

    /// Updater used by `AppRuntime::for_test`: supported operations all report
    /// unsupported before touching the runner.
    #[cfg(test)]
    pub(crate) fn unsupported_for_test() -> Self {
        Self::new(AppUpdaterDeps {
            supported: false,
            brew_program: "brew".to_string(),
            runner: Arc::new(ProcessCommandRunner),
            restart_launcher: Arc::new(|| Ok(())),
            check_interval: Duration::from_secs(60),
            initial_check_delay: Duration::from_secs(60),
        })
    }

    /// Supported updater with injectable commands/restart behavior for unit
    /// and command-dispatch tests.
    #[cfg(test)]
    pub(crate) fn for_test(
        runner: Arc<dyn UpdateCommandRunner>,
        restart_launcher: Arc<RestartLauncher>,
        check_interval: Duration,
        initial_check_delay: Duration,
    ) -> Self {
        Self::new(AppUpdaterDeps {
            supported: true,
            brew_program: "brew-test".to_string(),
            runner,
            restart_launcher,
            check_interval,
            initial_check_delay,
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
    pub(crate) async fn install_update(&self) -> Result<AppUpdateStatus, String> {
        self.ensure_supported()?;
        if self.status().phase == AppUpdatePhase::ReadyToRestart {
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

    /// Spawn the platform restart helper after the updated formula has been
    /// installed. The caller is responsible for the coordinated shutdown that
    /// lets the helper launch the newly installed binary.
    pub(crate) fn restart_to_update(&self) -> Result<(), String> {
        self.ensure_supported()?;
        if self.status().phase != AppUpdatePhase::ReadyToRestart {
            return Err("No installed update is ready for restart".to_string());
        }
        (self.restart_launcher)()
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
                "Automatic updates are available only for the Homebrew installation on macOS."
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
        let update_output = self.run_brew(BrewCommand::Update).await?;
        if !update_output.succeeded() {
            return Err(command_failure("brew update", &update_output));
        }
        let cask = self.fetch_formula_status().await?;
        if cask.outdated && cask.current_version != cask.installed_version {
            Ok(Some(cask.current_version))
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

    async fn fetch_formula_status(&self) -> Result<BrewPackageStatus, String> {
        let output = self.run_brew(BrewCommand::Info).await?;
        if !output.succeeded() {
            return Err(command_failure("brew info", &output));
        }
        parse_brew_formula_status(&output.stdout)
    }

    async fn run_brew(&self, command: BrewCommand) -> Result<UpdateCommandOutput, String> {
        let spec = self.brew_spec(command);
        let runner = Arc::clone(&self.runner);
        match tokio::task::spawn_blocking(move || runner.run(&spec)).await {
            Ok(result) => result,
            Err(error) => Err(format!("Homebrew command worker failed: {error}")),
        }
    }

    fn brew_spec(&self, command: BrewCommand) -> UpdateCommandSpec {
        let args = match command {
            BrewCommand::Update => vec!["update", "--quiet"],
            BrewCommand::Info => vec!["info", "--json=v2", FORMULA_FULL_NAME],
            BrewCommand::Upgrade => vec!["upgrade", FORMULA_FULL_NAME],
        }
        .into_iter()
        .map(str::to_string)
        .collect();
        // GUI apps on macOS often inherit a minimal PATH. Homebrew itself is
        // executed by absolute path when detected, but its private-cask download
        // strategy may shell out to `gh`/`git`; make the two supported brew
        // prefix bin directories available without shell interpolation.
        let inherited_path = std::env::var("PATH").unwrap_or_default();
        let mut env = vec![
            (
                "PATH".to_string(),
                format!("/opt/homebrew/bin:/usr/local/bin:{inherited_path}"),
            ),
            ("HOMEBREW_NO_ENV_HINTS".to_string(), "1".to_string()),
        ];
        if !matches!(command, BrewCommand::Update) {
            env.push(("HOMEBREW_NO_AUTO_UPDATE".to_string(), "1".to_string()));
        }
        UpdateCommandSpec {
            program: self.brew_program.clone(),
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
    Update,
    Info,
    Upgrade,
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
}

#[cfg(not(test))]
fn is_homebrew_managed_install() -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    is_homebrew_managed_executable(&exe)
}

#[cfg(not(test))]
fn detect_brew_program() -> String {
    for candidate in ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"] {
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
#[cfg(all(target_os = "macos", not(test)))]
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
    format!("/opt/homebrew/bin/{APP_BIN}")
}

/// Launch the updated binary only after this process exits. The shell script
/// is fixed and the PID/launch path are passed as separate arguments — no
/// user-controlled input is interpolated into a shell command. When the app
/// runs under `brew services` (launchd `keep_alive`) launchd also relaunches
/// it; the single-instance guard makes the two relaunch paths converge.
#[cfg(all(target_os = "macos", not(test)))]
fn spawn_macos_restart_helper() -> Result<(), String> {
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

#[cfg(all(not(target_os = "macos"), not(test)))]
fn spawn_macos_restart_helper() -> Result<(), String> {
    Err("restart-assisted updates are currently implemented only on macOS".to_string())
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
            Arc::new(|| Ok(())),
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
        assert_eq!(calls.len(), 4);
        assert_eq!(calls[0].args, vec!["update", "--quiet"]);
        assert_eq!(calls[1].args, vec!["info", "--json=v2", FORMULA_FULL_NAME]);
        assert_eq!(calls[2].args, vec!["upgrade", FORMULA_FULL_NAME]);
        assert!(
            !calls[0]
                .env
                .iter()
                .any(|(key, _)| key == "HOMEBREW_NO_AUTO_UPDATE")
        );
        assert!(
            calls[1]
                .env
                .iter()
                .any(|(key, value)| key == "HOMEBREW_NO_AUTO_UPDATE" && value == "1")
        );
    }

    #[tokio::test]
    async fn up_to_date_check_clears_available_version() {
        let runner = ScriptedRunner::new(vec![
            success(),
            formula_info("3.0.0", "3.0.0", TestCaskFreshness::Current),
        ]);
        let updater = test_updater(runner);

        let status = updater.check_for_updates().await.unwrap();

        assert_eq!(status.phase, AppUpdatePhase::UpToDate);
        assert_eq!(status.available_version, None);
    }

    #[tokio::test]
    async fn brew_update_failure_is_reported_without_available_version() {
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
    async fn failed_install_keeps_version_and_can_be_retried() {
        let runner = ScriptedRunner::new(vec![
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
            Arc::new(move || {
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
        let runner = ScriptedRunner::new(vec![success(), output(1, "", "info failed")]);
        let updater = test_updater(runner);

        let error = updater.check_for_updates().await.unwrap_err();

        assert!(error.contains("brew info failed"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
    }

    #[tokio::test]
    async fn brew_info_failure_during_install_verification_is_reported() {
        let runner = ScriptedRunner::new(vec![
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

        assert!(error.contains("Homebrew command worker failed"), "{error}");
        assert_eq!(updater.status().phase, AppUpdatePhase::Error);
    }

    #[tokio::test]
    async fn auto_update_loop_logs_check_failure_and_continues_waiting() {
        let runner = ScriptedRunner::new(vec![output(1, "", "automatic brew update failed")]);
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
            Arc::new(|| Ok(())),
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
}
