//! Pairing/connection orchestration state for the wireless setup wizard.
//!
//! The wizard is inherently asynchronous and user-driven: discovery tasks,
//! blocking `adb pair`/`adb connect` calls and UI submissions interleave.
//! `PairingOrchestrator` is the single authority that decides whether a
//! result produced by any of those pieces still belongs to the live attempt.
//! Attempts are superseded with one [`CancellationToken`]; every task that
//! can write user-visible state carries the attempt token and re-checks it
//! after un-cancellable blocking work completes.

use chrono::Utc;
use serde::Serialize;
use tokio_util::sync::CancellationToken;

/// Pairing method selected in the wireless wizard.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PairingMethod {
    /// QR-code pairing (`studio-*` mDNS service plus one-time password).
    Qr,
    /// Manual IP/port plus six-digit pairing-code entry.
    Manual,
    /// No pairing — the device was paired before, so the wizard jumps
    /// straight to the connect-endpoint entry.
    Skip,
}

/// Coarse stage of one pairing/connection attempt.
///
/// Unlike the legacy snapshot `phase` strings (which drive which form the
/// frontend renders), this state machine describes what the backend is
/// actually doing. It is deliberately small and monotonic apart from retries
/// and cancellation: `Pairing` can be re-entered for a retry, and `Failed` /
/// `Finished` are terminal for the current action but do not prevent the
/// user from submitting another action within the same attempt.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PairingStage {
    /// No pairing attempt is active.
    #[default]
    Idle,
    /// Looking for the phone's `_adb-tls-pairing` advertisement.
    DiscoveringPairing,
    /// A pair exchange is in progress.
    Pairing,
    /// Pairing succeeded; the pair reply's guid is known when adb provides it.
    Paired,
    /// Looking for the paired host's post-pair `_adb-tls-connect` endpoint.
    ResolvingConnect,
    /// `adb connect` is in flight.
    Connecting,
    /// The server accepted the connect; waiting for the transport to become
    /// an online device.
    VerifyingOnline,
    /// The endpoint materialized online.
    Finished,
    /// The current action failed. `failure_kind` carries the actionable
    /// classification and `retryable` says whether retrying the same step is
    /// meaningful.
    Failed,
}

/// Typed failure classification consumed by the frontend instead of regex
/// scraping adb's human-readable output.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum WizardFailureKind {
    /// adb cannot distinguish a mistyped pairing code from a pairing
    /// connection dropped mid-handshake.
    WrongPairingCodeOrDropped,
    /// The pairing endpoint did not accept a connection (stale
    /// advertisement, phone offline, or a different LAN segment).
    PairingEndpointUnreachable,
    /// The local adb server or its pairing stack failed; restarting it is
    /// the plausible repair.
    AdbServerFault,
    /// No pairing advertisement appeared inside the discovery window.
    PairingDiscoveryTimeout,
    /// No post-pair connect advertisement appeared inside the discovery
    /// window.
    ConnectDiscoveryTimeout,
    /// `adb connect` itself failed.
    ConnectFailed,
    /// `adb connect` was acknowledged but the endpoint never became an
    /// online device — typically a stale mDNS advertisement.
    ConnectVerificationFailed,
    /// No recognized failure marker; `failure_detail` carries the raw text.
    Unknown,
}

/// Structured wizard progress/state event.
///
/// This is state-bearing: the newest copy is embedded in diagnostics
/// snapshots for bootstrap/resync and every transition is also broadcast as
/// a revisioned `wizard.progress` event for immediate updates.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WizardProgress {
    /// Monotonic attempt identifier. Results tagged with an older attempt
    /// are discarded after reset/supersession.
    pub attempt: u64,
    /// Current backend stage.
    pub stage: PairingStage,
    /// Pairing method for this attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<PairingMethod>,
    /// Pairing endpoint (`ip:port`) involved in the current/last pair step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pairing_endpoint: Option<String>,
    /// Connect endpoint (`ip:port`) resolved or submitted for the final
    /// connection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connect_endpoint: Option<String>,
    /// Device guid parsed from the successful pair reply; identical to the
    /// connect mDNS instance name when adb reports it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guid: Option<String>,
    /// Typed failure classification, if the current stage/action produced
    /// one. Advisory failures can appear outside [`PairingStage::Failed`]
    /// while an automatic retry is still in progress.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_kind: Option<WizardFailureKind>,
    /// Raw backend detail for diagnostics. The UI localizes
    /// `failure_kind`; this string is fallback/debug context only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_detail: Option<String>,
    /// Whether repeating the failed user action is meaningful.
    pub retryable: bool,
    /// Unix timestamp (milliseconds) of this transition.
    pub updated_at_ms: i64,
    /// Monotonic per-orchestrator transition sequence. Unlike the
    /// millisecond timestamp this cannot tie, so a bootstrap/snapshot can
    /// never overwrite a newer streamed progress state with a stale one.
    pub sequence: u64,
}

impl Default for WizardProgress {
    fn default() -> Self {
        Self {
            attempt: 0,
            stage: PairingStage::Idle,
            method: None,
            pairing_endpoint: None,
            connect_endpoint: None,
            guid: None,
            failure_kind: None,
            failure_detail: None,
            retryable: false,
            updated_at_ms: 0,
            sequence: 0,
        }
    }
}

impl WizardProgress {
    fn new(attempt: u64, stage: PairingStage, method: Option<PairingMethod>) -> Self {
        Self {
            attempt,
            stage,
            method,
            updated_at_ms: Utc::now().timestamp_millis(),
            ..Self::default()
        }
    }

    fn clear_failure(&mut self) {
        self.failure_kind = None;
        self.failure_detail = None;
        self.retryable = false;
    }

    fn touch(&mut self, sequence: u64) {
        self.updated_at_ms = Utc::now().timestamp_millis();
        self.sequence = sequence;
    }
}

/// Map the wire-level pair classifier to the public wizard failure kind.
pub(crate) const fn failure_from_pair_failure(
    failure: crate::adb::PairFailure,
) -> WizardFailureKind {
    match failure {
        crate::adb::PairFailure::WrongPasswordOrDropped => {
            WizardFailureKind::WrongPairingCodeOrDropped
        }
        crate::adb::PairFailure::EndpointUnreachable => {
            WizardFailureKind::PairingEndpointUnreachable
        }
        crate::adb::PairFailure::ServerFault => WizardFailureKind::AdbServerFault,
        crate::adb::PairFailure::Unknown => WizardFailureKind::Unknown,
    }
}

/// Whether a failure is terminal for the current action or only advisory
/// while automatic retry/discovery continues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FailureDisposition {
    /// Move the state machine to [`PairingStage::Failed`].
    Terminal,
    /// Keep the current stage; automatic recovery is still underway or the
    /// user can continue manually.
    Advisory,
}

/// Whether repeating the failed user action is meaningful.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FailureRetryability {
    /// The user can retry the same step (after correcting input, if needed).
    Retryable,
    /// There is no standalone action to retry; continue manually or wait.
    NotRetryable,
}

impl FailureRetryability {
    const fn is_retryable(self) -> bool {
        matches!(self, Self::Retryable)
    }
}

/// Token + id identifying one live pairing attempt.
#[derive(Clone, Debug)]
pub(crate) struct PairingAttempt {
    /// Monotonic attempt id.
    pub(crate) id: u64,
    /// Cancellation token shared by every task spawned for this attempt.
    pub(crate) token: CancellationToken,
}

/// Role of a tracked background task. Task roles let a later stage stop only
/// the obsolete discovery work without superseding the whole attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PairingTaskKind {
    /// QR scan → pair → resolve workflow.
    QrWorkflow,
    /// Manual pairing endpoint discovery.
    ManualPairingDiscovery,
    /// Post-pair connect endpoint discovery.
    ConnectDiscovery,
}

struct TrackedTask {
    attempt: u64,
    kind: PairingTaskKind,
    handle: tokio::task::JoinHandle<()>,
}

impl std::fmt::Debug for TrackedTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrackedTask")
            .field("attempt", &self.attempt)
            .field("kind", &self.kind)
            .field("finished", &self.handle.is_finished())
            .finish()
    }
}

#[derive(Debug)]
struct PairingOrchestratorState {
    attempt: u64,
    cancel: CancellationToken,
    progress: WizardProgress,
    sequence: u64,
    tasks: Vec<TrackedTask>,
}

/// Single cancellation/supersession authority for pairing work.
///
/// The state lock is held only for synchronous bookkeeping. Join handles are
/// aborted (a non-blocking operation) but never awaited while the lock is
/// held.
#[derive(Debug)]
pub(crate) struct PairingOrchestrator {
    state: parking_lot::Mutex<PairingOrchestratorState>,
}

impl PairingOrchestrator {
    /// Create an idle orchestrator.
    pub(crate) fn new() -> Self {
        Self {
            state: parking_lot::Mutex::new(PairingOrchestratorState {
                attempt: 0,
                cancel: CancellationToken::new(),
                progress: WizardProgress::default(),
                sequence: 0,
                tasks: Vec::new(),
            }),
        }
    }

    /// Latest progress state.
    pub(crate) fn progress(&self) -> WizardProgress {
        self.state.lock().progress.clone()
    }

    /// Return the live attempt, or `None` when the machine is idle/cancelled.
    pub(crate) fn current_attempt(&self) -> Option<PairingAttempt> {
        let state = self.state.lock();
        if state.progress.stage == PairingStage::Idle || state.cancel.is_cancelled() {
            return None;
        }
        Some(PairingAttempt {
            id: state.attempt,
            token: state.cancel.clone(),
        })
    }

    /// Return the live attempt if it uses `method`.
    pub(crate) fn current_attempt_for_method(
        &self,
        method: PairingMethod,
    ) -> Option<PairingAttempt> {
        let state = self.state.lock();
        if state.progress.method == Some(method)
            && state.progress.stage != PairingStage::Idle
            && !state.cancel.is_cancelled()
        {
            Some(PairingAttempt {
                id: state.attempt,
                token: state.cancel.clone(),
            })
        } else {
            None
        }
    }

    /// Supersede all current work and begin a fresh attempt.
    pub(crate) fn begin_attempt(
        &self,
        method: PairingMethod,
        stage: PairingStage,
    ) -> (PairingAttempt, WizardProgress) {
        let mut state = self.state.lock();
        abort_all_tasks(&mut state);
        state.cancel.cancel();
        let token = CancellationToken::new();
        state.cancel = token.clone();
        state.attempt += 1;
        state.sequence += 1;
        state.progress = WizardProgress::new(state.attempt, stage, Some(method));
        state.progress.sequence = state.sequence;
        (
            PairingAttempt {
                id: state.attempt,
                token,
            },
            state.progress.clone(),
        )
    }

    /// Cancel and supersede whatever is active, returning the machine to
    /// idle. Blocking adb syscalls cannot be interrupted, but their results
    /// fail the attempt check when they return.
    pub(crate) fn cancel_current(&self) -> WizardProgress {
        let mut state = self.state.lock();
        abort_all_tasks(&mut state);
        state.cancel.cancel();
        state.cancel = CancellationToken::new();
        state.attempt += 1;
        state.sequence += 1;
        state.progress = WizardProgress::new(state.attempt, PairingStage::Idle, None);
        state.progress.sequence = state.sequence;
        state.progress.clone()
    }

    /// Whether `attempt` still owns the right to mutate user-visible state.
    pub(crate) fn is_active(&self, attempt: &PairingAttempt) -> bool {
        let state = self.state.lock();
        state.attempt == attempt.id && !state.cancel.is_cancelled()
    }

    /// Transition the live attempt to `stage`, clearing any previous failure
    /// and then applying `configure` atomically. Returns the published
    /// progress, or `None` when the attempt was already superseded.
    pub(crate) fn transition_with(
        &self,
        attempt: &PairingAttempt,
        stage: PairingStage,
        configure: impl FnOnce(&mut WizardProgress),
    ) -> Option<WizardProgress> {
        let mut state = self.state.lock();
        if state.attempt != attempt.id || state.cancel.is_cancelled() {
            return None;
        }
        state.progress.stage = stage;
        state.progress.clear_failure();
        configure(&mut state.progress);
        state.sequence += 1;
        let sequence = state.sequence;
        state.progress.touch(sequence);
        Some(state.progress.clone())
    }

    /// Mutate contextual fields without changing the stage. Failure fields
    /// are preserved; use [`Self::record_failure`] or a stage transition to
    /// change them deliberately.
    pub(crate) fn update_with(
        &self,
        attempt: &PairingAttempt,
        configure: impl FnOnce(&mut WizardProgress),
    ) -> Option<WizardProgress> {
        let mut state = self.state.lock();
        if state.attempt != attempt.id || state.cancel.is_cancelled() {
            return None;
        }
        configure(&mut state.progress);
        state.sequence += 1;
        let sequence = state.sequence;
        state.progress.touch(sequence);
        Some(state.progress.clone())
    }

    /// Record a typed failure. Terminal failures move the machine to
    /// [`PairingStage::Failed`]; advisory failures keep the current stage so
    /// automatic retry/discovery can continue.
    pub(crate) fn record_failure(
        &self,
        attempt: &PairingAttempt,
        kind: WizardFailureKind,
        detail: impl Into<String>,
        retryability: FailureRetryability,
        disposition: FailureDisposition,
    ) -> Option<WizardProgress> {
        self.update_with(attempt, |progress| {
            if disposition == FailureDisposition::Terminal {
                progress.stage = PairingStage::Failed;
            }
            progress.failure_kind = Some(kind);
            let detail = detail.into();
            if detail.is_empty() {
                progress.failure_detail = None;
            } else {
                progress.failure_detail = Some(detail);
            }
            progress.retryable = retryability.is_retryable();
        })
    }

    /// Track a spawned task for cancellation/supersession bookkeeping.
    /// Returns the handle back in `Err` when the attempt was already
    /// superseded, so the caller can abort it without cloning or wrapping
    /// the join handle.
    pub(crate) fn track_task(
        &self,
        attempt: &PairingAttempt,
        kind: PairingTaskKind,
        handle: tokio::task::JoinHandle<()>,
    ) -> Result<(), tokio::task::JoinHandle<()>> {
        let mut state = self.state.lock();
        state.tasks.retain(|task| !task.handle.is_finished());
        if state.attempt != attempt.id || state.cancel.is_cancelled() {
            return Err(handle);
        }
        state.tasks.push(TrackedTask {
            attempt: attempt.id,
            kind,
            handle,
        });
        drop(state);
        Ok(())
    }

    /// Abort running tasks of `kind` belonging to `attempt` without
    /// superseding the attempt itself.
    pub(crate) fn abort_tasks(&self, attempt: &PairingAttempt, kind: PairingTaskKind) {
        let mut state = self.state.lock();
        let mut kept = Vec::with_capacity(state.tasks.len());
        for task in state.tasks.drain(..) {
            if task.attempt == attempt.id && task.kind == kind {
                task.handle.abort();
            } else {
                kept.push(task);
            }
        }
        state.tasks = kept;
    }

    /// Whether a task of `kind` is still running for the current attempt.
    pub(crate) fn has_running_task(&self, kind: PairingTaskKind) -> bool {
        let state = self.state.lock();
        state.tasks.iter().any(|task| {
            task.attempt == state.attempt && task.kind == kind && !task.handle.is_finished()
        })
    }
}

fn abort_all_tasks(state: &mut PairingOrchestratorState) {
    for task in state.tasks.drain(..) {
        task.handle.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run a future on a current-thread Tokio runtime without enabling the
    /// OS io driver. These tests exercise task bookkeeping only, and avoiding
    /// `#[tokio::test]`'s `enable_all` runtime keeps them executable under
    /// Miri (which cannot create kqueue/epoll selectors).
    fn block_on_no_io<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("current-thread test runtime builds")
            .block_on(future)
    }

    #[test]
    fn begin_supersedes_prior_attempt_and_cancel_invalidates_it() {
        let orchestrator = PairingOrchestrator::new();
        let (first, progress) =
            orchestrator.begin_attempt(PairingMethod::Manual, PairingStage::DiscoveringPairing);
        assert_eq!(progress.attempt, 1);
        assert!(orchestrator.is_active(&first));

        let (second, progress) =
            orchestrator.begin_attempt(PairingMethod::Qr, PairingStage::DiscoveringPairing);
        assert_eq!(progress.attempt, 2);
        assert!(!orchestrator.is_active(&first));
        assert!(orchestrator.is_active(&second));

        let idle = orchestrator.cancel_current();
        assert_eq!(idle.stage, PairingStage::Idle);
        assert!(!orchestrator.is_active(&second));
        assert!(orchestrator.current_attempt().is_none());
    }

    #[test]
    fn transitions_clear_failures_and_are_rejected_after_supersession() {
        let orchestrator = PairingOrchestrator::new();
        let (attempt, _) =
            orchestrator.begin_attempt(PairingMethod::Manual, PairingStage::DiscoveringPairing);
        let failed = orchestrator
            .record_failure(
                &attempt,
                WizardFailureKind::PairingEndpointUnreachable,
                "host is down",
                FailureRetryability::Retryable,
                FailureDisposition::Terminal,
            )
            .expect("live attempt accepts failure");
        assert_eq!(failed.stage, PairingStage::Failed);
        assert_eq!(
            failed.failure_kind,
            Some(WizardFailureKind::PairingEndpointUnreachable)
        );

        let retry = orchestrator
            .transition_with(&attempt, PairingStage::Pairing, |progress| {
                progress.pairing_endpoint = Some("10.0.0.2:37000".to_string());
            })
            .expect("same attempt can retry after failure");
        assert_eq!(retry.stage, PairingStage::Pairing);
        assert_eq!(retry.failure_kind, None);
        assert_eq!(retry.pairing_endpoint.as_deref(), Some("10.0.0.2:37000"));

        let _ = orchestrator.cancel_current();
        assert!(
            orchestrator
                .transition_with(&attempt, PairingStage::Finished, |_| {})
                .is_none(),
            "superseded attempts must not publish transitions"
        );
    }

    #[test]
    fn updates_stop_after_supersession_and_empty_failure_detail_is_cleared() {
        let orchestrator = PairingOrchestrator::new();
        let (attempt, _) =
            orchestrator.begin_attempt(PairingMethod::Manual, PairingStage::DiscoveringPairing);
        let advisory = orchestrator
            .record_failure(
                &attempt,
                WizardFailureKind::PairingDiscoveryTimeout,
                "",
                FailureRetryability::NotRetryable,
                FailureDisposition::Advisory,
            )
            .expect("live attempt accepts an advisory failure");
        assert_eq!(advisory.stage, PairingStage::DiscoveringPairing);
        assert_eq!(advisory.failure_detail, None);
        assert!(!advisory.retryable);

        let updated = orchestrator
            .update_with(&attempt, |progress| {
                progress.pairing_endpoint = Some("10.0.0.2:37000".to_string());
            })
            .expect("live attempt accepts context updates");
        assert_eq!(updated.pairing_endpoint.as_deref(), Some("10.0.0.2:37000"));

        let _ = orchestrator.cancel_current();
        assert!(
            orchestrator.update_with(&attempt, |_| {}).is_none(),
            "superseded attempts must not publish context updates"
        );
    }

    #[test]
    fn transition_sequence_is_tie_free_and_monotonic() {
        let orchestrator = PairingOrchestrator::new();
        let (attempt, initial) =
            orchestrator.begin_attempt(PairingMethod::Manual, PairingStage::DiscoveringPairing);
        let pairing = orchestrator
            .transition_with(&attempt, PairingStage::Pairing, |_| {})
            .expect("live attempt transitions");
        let paired = orchestrator
            .transition_with(&attempt, PairingStage::Paired, |_| {})
            .expect("live attempt transitions again");
        assert!(initial.sequence < pairing.sequence);
        assert!(pairing.sequence < paired.sequence);

        let reset = orchestrator.cancel_current();
        assert!(paired.sequence < reset.sequence);
    }

    #[test]
    fn task_tracking_and_role_abort() {
        block_on_no_io(async {
            let orchestrator = PairingOrchestrator::new();
            let (attempt, _) =
                orchestrator.begin_attempt(PairingMethod::Manual, PairingStage::DiscoveringPairing);
            let first = tokio::spawn(std::future::pending());
            let second = tokio::spawn(std::future::pending());
            assert!(
                orchestrator
                    .track_task(&attempt, PairingTaskKind::ManualPairingDiscovery, first)
                    .is_ok()
            );
            assert!(
                orchestrator
                    .track_task(&attempt, PairingTaskKind::ConnectDiscovery, second)
                    .is_ok()
            );
            assert!(orchestrator.has_running_task(PairingTaskKind::ManualPairingDiscovery));
            assert!(orchestrator.has_running_task(PairingTaskKind::ConnectDiscovery));

            orchestrator.abort_tasks(&attempt, PairingTaskKind::ManualPairingDiscovery);
            tokio::task::yield_now().await;
            assert!(!orchestrator.has_running_task(PairingTaskKind::ManualPairingDiscovery));
            assert!(orchestrator.has_running_task(PairingTaskKind::ConnectDiscovery));
        });
    }

    #[test]
    fn superseded_task_spawn_is_returned_and_tracked_task_debug_is_compact() {
        block_on_no_io(async {
            let orchestrator = PairingOrchestrator::new();
            let (attempt, _) =
                orchestrator.begin_attempt(PairingMethod::Manual, PairingStage::DiscoveringPairing);
            let debug_handle = tokio::spawn(async {});
            let debug = format!(
                "{:?}",
                TrackedTask {
                    attempt: attempt.id,
                    kind: PairingTaskKind::ConnectDiscovery,
                    handle: debug_handle,
                }
            );
            assert!(debug.contains("TrackedTask"), "{debug}");
            assert!(debug.contains("ConnectDiscovery"), "{debug}");

            let _ = orchestrator.cancel_current();
            let rejected = tokio::spawn(std::future::pending());
            let rejected = orchestrator
                .track_task(&attempt, PairingTaskKind::ConnectDiscovery, rejected)
                .expect_err("a superseded attempt must get its spawn handle back");
            rejected.abort();
            tokio::task::yield_now().await;
            assert!(rejected.is_finished());
        });
    }

    #[test]
    fn failure_mapping_covers_pair_failure_variants() {
        assert_eq!(
            failure_from_pair_failure(crate::adb::PairFailure::WrongPasswordOrDropped),
            WizardFailureKind::WrongPairingCodeOrDropped
        );
        assert_eq!(
            failure_from_pair_failure(crate::adb::PairFailure::EndpointUnreachable),
            WizardFailureKind::PairingEndpointUnreachable
        );
        assert_eq!(
            failure_from_pair_failure(crate::adb::PairFailure::ServerFault),
            WizardFailureKind::AdbServerFault
        );
        assert_eq!(
            failure_from_pair_failure(crate::adb::PairFailure::Unknown),
            WizardFailureKind::Unknown
        );
    }
}
