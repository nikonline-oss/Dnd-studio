//! Isolated host for executable plugin bundles.
//!
//! This crate is the process boundary from
//! [the security contract](../../docs/plugin-runtime-security.md): every invocation runs in a
//! disposable helper process that never sees the campaign database, the IPC layer or a commit
//! path. The host enforces explicit budgets, keeps a bounded admission queue, fences late or
//! stale results and turns every failure into a structured [`HostError`].
//!
//! Scope of this slice: no OS rights isolation, so only internal fixtures may be executed
//! ([`ExecutionTrust`]). Untrusted packages stay declarative until the OS adapter, grants and
//! SDK land in later EV tasks. Nothing here activates plugins in a campaign, and ADR-0063
//! remains a proposal.
//!
//! Layout:
//!
//! - [`budget`] — mandatory non-zero budgets; a missing limit is a refusal, not a default.
//! - [`profile`] — the fixed deny-all JS profile used by the helper.
//! - [`frame`] — one bounded length-prefixed JSON frame in each direction.
//! - [`fencing`] — invocation identity echoed by the helper and checked by the host.
//! - [`admission`] — per-campaign and global slots, saturation is backpressure, crash cooldown.
//! - [`host`] — spawn, deadline, cancellation, bounded readers and result classification.
//! - [`worker`] — the helper side: a fresh realm per invocation, no shared state.

pub mod admission;
pub mod budget;
pub mod error;
pub mod fencing;
pub mod frame;
pub mod host;
pub mod outcome;
pub mod profile;
pub mod source;
pub mod store;
pub mod worker;

pub use budget::{HostPolicy, ResolvedPolicy};
pub use error::HostError;
pub use fencing::{GuestReport, InvocationId, REPORT_VERSION};
pub use host::{CancelHandle, HelperLocation, Host, HostOutcome, InvokeRequest};
pub use outcome::GuestOutcome;
pub use source::{AllowedSource, ExecutionTrust};
pub use store::{CacheHints, Overlay, PluginNamespace, StoreError};

/// Whether this build has a verified helper adapter for the current platform.
///
/// The Linux adapter is the only one this slice supports. Other platforms fail closed instead of
/// falling back to an unsandboxed in-process thread.
pub fn platform_support() -> Result<(), HostError> {
    if cfg!(target_os = "linux") {
        Ok(())
    } else {
        Err(HostError::Unsupported(std::env::consts::OS))
    }
}
