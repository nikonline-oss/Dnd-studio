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
    /// The campaign seed is missing and the OS could not supply one; no roll can be audited.
    #[error("dice entropy is unavailable")]
    EntropyUnavailable,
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
        }
    }
}
