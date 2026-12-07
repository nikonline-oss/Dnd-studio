//! Public bounds, prepared output and stable error codes for the effects bridge.
//!
//! Namespace handling in this crate checks only syntax and a positive generation. It does not
//! prove outcome success, source or archive identity, pinning, or freshness; those remain the
//! future caller's responsibility.

use std::fmt;

use dnd_plugin_host::{CacheWrite, SdkReject};
use dnd_protocol::{Event, plugin_store::PluginStoreError};

/// Positive invocation budgets for one reported batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectLimits {
    count: usize,
    bytes: usize,
}

impl EffectLimits {
    /// Creates positive count and byte limits. Zero is not a default.
    pub fn new(count: usize, bytes: usize) -> Result<Self, PrepareError> {
        if count == 0 || bytes == 0 {
            return Err(PrepareError::InvalidLimits);
        }
        Ok(Self { count, bytes })
    }

    pub(crate) const fn count(self) -> usize {
        self.count
    }

    pub(crate) const fn bytes(self) -> usize {
        self.bytes
    }
}

/// Output of [`crate::prepare_effects`]: plain, forgeable public data, not a proof.
///
/// The fields are public and mutable, so callers can construct or alter this value. It is not
/// proof even of the bridge checks; it is not evidence, a capability, or authority. Do not
/// treat it as commit success, a receipt, or permission to use the cache. The future caller
/// must still verify outcome success, identity, pinning, freshness, actor, fencing, readsets,
/// entropy, and commit.
#[derive(Debug, PartialEq)]
pub struct PreparedEffects {
    /// Zero to two facts, store before journal. Empty events do not prove commit success.
    pub events: Vec<Event>,
    /// SDK-validated cache writes, in call order and not stamped, committed, or permitted here.
    pub cache_writes: Vec<CacheWrite>,
}

/// Why a reported batch could not be prepared. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareError {
    /// The namespace is not a lowercase SHA-256 with a positive generation.
    NamespaceInvalid,
    /// A limit was zero.
    InvalidLimits,
    /// The batch carried dice draws this bridge cannot audit.
    DiceAuditUnavailable,
    /// The SDK refused the batch.
    Sdk(SdkReject),
    /// The protocol refused the mapped facts.
    Protocol(PluginStoreError),
}

impl PrepareError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::NamespaceInvalid => "namespace_invalid",
            Self::InvalidLimits => "effects_limits_invalid",
            Self::DiceAuditUnavailable => "dice_audit_unavailable",
            Self::Sdk(error) => error.code(),
            Self::Protocol(error) => error.code(),
        }
    }
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for PrepareError {}
