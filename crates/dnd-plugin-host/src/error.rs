//! Structured failures of the host boundary.
//!
//! Every failure has a stable [`HostError::code`] for callers and the UI. A guest's own mistake
//! is reported as [`GuestOutcome`](crate::GuestOutcome) inside a successful invocation; only
//! broken policy, transport, supervision or fencing becomes a `HostError`.

use thiserror::Error;

/// A failure of the host itself, never a guest exception.
#[derive(Debug, Error)]
pub enum HostError {
    /// A mandatory budget is missing, zero or inconsistent.
    #[error("the host policy is invalid: {0}")]
    InvalidPolicy(String),
    /// The helper binary is missing or cannot be started.
    #[error("the runtime helper is unavailable: {0}")]
    HelperUnavailable(String),
    /// No verified helper adapter exists for this platform.
    #[error("this platform has no verified runtime adapter: {0}")]
    Unsupported(&'static str),
    /// The per-campaign or global admission queue is full.
    #[error("the host is at capacity for this campaign")]
    Backpressure,
    /// The host is cooling down after repeated helper failures.
    #[error("the host is cooling down after repeated helper failures")]
    Cooldown,
    /// The invocation was cancelled before a report arrived.
    #[error("the invocation was cancelled")]
    Cancelled,
    /// The helper exceeded the independent supervision deadline.
    #[error("the invocation exceeded the supervision deadline")]
    Deadline,
    /// The request frame is larger than the input budget.
    #[error("the invocation input exceeds its budget ({0} bytes)")]
    InputTooLarge(usize),
    /// The caller's snapshot cannot be framed: not JSON, not an object or an invalid store key.
    #[error("the invocation snapshot is not acceptable: {0}")]
    InvalidInput(&'static str),
    /// The helper reported a staged batch the SDK contract refuses.
    #[error("the helper reported staged effects the SDK contract refuses ({0})")]
    InvalidEffects(&'static str),
    /// A retry of an attempt seen before arrived with different dice entropy.
    #[error("the retry of this attempt brought different dice entropy")]
    DiceEntropyReused,
    /// The helper produced no parseable report.
    #[error("the helper returned no usable report: {0}")]
    InvalidReport(&'static str),
    /// The report does not belong to this invocation, generation or content hash.
    #[error("the helper result belongs to another invocation or generation")]
    StaleResult,
    /// The helper stopped without sending a report.
    #[error("the helper stopped before reporting ({0})")]
    WorkerExit(String),
    /// The helper frame exceeds its budget.
    #[error("the helper frame exceeds its budget ({0} bytes)")]
    FrameTooLarge(usize),
    /// The helper's own report shows surroundings the policy did not install.
    #[error("the helper started without the required hardening: {0}")]
    Unsandboxed(&'static str),
    /// The source is a package, and this build may not execute packages yet.
    #[error("this build does not execute package sources: {0}")]
    UntrustedSource(&'static str),
    /// Any other supervision failure.
    #[error("the host failed to supervise the helper: {0}")]
    Io(String),
}

impl HostError {
    /// Stable machine-readable code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidPolicy(_) => "invalid_policy",
            Self::HelperUnavailable(_) => "helper_unavailable",
            Self::Unsupported(_) => "unsupported_platform",
            Self::Backpressure => "backpressure",
            Self::Cooldown => "cooldown",
            Self::Cancelled => "cancelled",
            Self::Deadline => "deadline",
            Self::InputTooLarge(_) => "input_too_large",
            Self::InvalidInput(_) => "invalid_input",
            Self::InvalidEffects(_) => "invalid_effects",
            Self::DiceEntropyReused => "dice_entropy_reused",
            Self::InvalidReport(_) => "invalid_report",
            Self::StaleResult => "stale_result",
            Self::WorkerExit(_) => "worker_exit",
            Self::FrameTooLarge(_) => "frame_too_large",
            Self::Unsandboxed(_) => "unsandboxed",
            Self::UntrustedSource(_) => "untrusted_source",
            Self::Io(_) => "io",
        }
    }

    /// Whether the helper itself failed, as opposed to policy, admission or cancellation.
    ///
    /// Helper failures feed the restart budget; a cancelled or rejected invocation does not.
    pub(crate) fn counts_as_helper_failure(&self) -> bool {
        matches!(
            self,
            Self::WorkerExit(_)
                | Self::InvalidReport(_)
                | Self::InvalidEffects(_)
                | Self::FrameTooLarge(_)
                | Self::Io(_)
        )
    }
}
