//! Failures of one orchestrated plugin run, with stable codes for callers and the UI.
//!
//! A guest that refuses on its own (`interrupt`, `memory_limit`, `stack_limit`, an exception, a
//! refused SDK call) is reported as [`RunError::Guest`], not as a host failure: nothing was
//! written, and the caller may retry. A broken package identity, a missing plugin or a rejected
//! effect batch never reaches the guest or the database.

use dnd_db::EngineError;
use dnd_plugin_adapter::PrepareError;
use dnd_plugin_host::{GuestOutcome, HostError};
use thiserror::Error;

/// Why an installed package could not be turned into a runnable source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunErrorKind {
    /// The campaign folder has no archive for this plugin.
    PackageMissing,
    /// The archive's own hash differs from the one the campaign recorded.
    PackageHashMismatch,
    /// The archive is a valid package of a non-executable format.
    PackageNotSource,
    /// Inspection or the identity check refused the archive.
    PackageInvalid,
}

impl RunErrorKind {
    /// Stable machine-readable code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::PackageMissing => "package_missing",
            Self::PackageHashMismatch => "package_hash_mismatch",
            Self::PackageNotSource => "package_not_source",
            Self::PackageInvalid => "package_invalid",
        }
    }
}

/// Why a run did not produce committed facts.
#[derive(Debug, Error)]
pub enum RunError {
    /// The envelope does not carry `invoke_plugin_entrypoint`.
    #[error("this envelope is not a plugin invocation")]
    NotAnInvocation,
    /// `recall_intent` or the commit failed at the storage layer.
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// The helper process failed: missing helper, deadline, malformed report, stale result.
    #[error(transparent)]
    Host(#[from] HostError),
    /// The reported effects did not pass the adapter's checks.
    #[error(transparent)]
    Prepare(#[from] PrepareError),
    /// The guest itself refused or failed; nothing was committed.
    #[error("the plugin run ended with `{outcome:?}`: {detail}")]
    Guest {
        /// Classified guest outcome.
        outcome: GuestOutcome,
        /// Bounded diagnostic from the helper, when it produced one.
        detail: String,
    },
    /// The blocking guest thread could not be joined.
    #[error("the guest worker could not be joined")]
    Join,
    /// The snapshot handed to the guest could not be serialized.
    #[error("the invocation view could not be serialized")]
    ViewUnavailable,
    /// Fresh entropy could not be drawn; a roll without it cannot be audited.
    #[error("dice entropy is unavailable")]
    EntropyUnavailable,
    /// The installed package could not be read as a runnable source.
    #[error("the installed package is unusable: {kind:?} ({detail})")]
    Package {
        /// Which check failed.
        kind: RunErrorKind,
        /// Bounded detail, safe to show a GM.
        detail: String,
    },
}

impl RunError {
    /// Builds a package refusal.
    pub(crate) fn package(kind: RunErrorKind, detail: String) -> Self {
        Self::Package { kind, detail }
    }
}

impl RunError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotAnInvocation => "not_an_invocation",
            Self::Engine(error) => match error {
                EngineError::Db(_) => "storage",
                EngineError::SeqExhausted => "seq_exhausted",
            },
            Self::Host(error) => error.code(),
            Self::Prepare(error) => (*error).code(),
            Self::Guest { .. } => "guest_refused",
            Self::Join => "worker_join",
            Self::ViewUnavailable => "view_unavailable",
            Self::EntropyUnavailable => "entropy_unavailable",
            Self::Package { kind, .. } => kind.code(),
        }
    }
}
