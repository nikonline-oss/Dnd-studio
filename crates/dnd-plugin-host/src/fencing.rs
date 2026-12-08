//! Invocation identity and result fencing.
//!
//! A result is accepted only when it echoes the attempt, the package generation and both content
//! hashes of the invocation that produced it. A restarted or upgraded package therefore cannot
//! return a result that belongs to its previous content, and a late reply after cancellation is
//! rejected instead of being applied.

use serde::{Deserialize, Serialize};

use crate::outcome::GuestOutcome;

/// Report format version understood by the host.
pub const REPORT_VERSION: u8 = 4;

/// Request format version understood by the helper.
pub const REQUEST_VERSION: u8 = 4;

/// Identity of one invocation attempt.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InvocationId {
    /// Monotonic attempt number assigned by the caller.
    pub attempt: u64,
    /// Package generation this attempt runs against.
    pub generation: u64,
    /// SHA-256 of the allowed source bundle.
    pub package_sha256: String,
    /// SHA-256 of the immutable input.
    pub input_sha256: String,
}

/// What the helper sends back for exactly one invocation.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GuestReport {
    /// Report format version.
    pub version: u8,
    /// Identity this result belongs to.
    pub invocation: InvocationId,
    /// Classified guest outcome.
    pub outcome: GuestOutcome,
    /// Value within the output budget, if any.
    pub value: Option<String>,
    /// Short diagnostic detail, bounded by the helper.
    pub detail: Option<String>,
    /// Staged effects the guest asked for; empty on every refusal.
    #[serde(default)]
    pub effects: crate::sdk::SdkEffects,
    /// What the helper observed about its own surroundings at startup (EV-1.1b).
    #[serde(default)]
    pub startup: Option<crate::probe::StartupFacts>,
}

impl GuestReport {
    /// A report without a value or detail, used for failures.
    pub fn new(invocation: InvocationId, outcome: GuestOutcome) -> Self {
        Self {
            version: REPORT_VERSION,
            invocation,
            outcome,
            value: None,
            detail: None,
            effects: crate::sdk::SdkEffects::default(),
            startup: None,
        }
    }

    /// Attaches what the helper observed about its surroundings.
    pub fn with_startup(mut self, facts: Option<crate::probe::StartupFacts>) -> Self {
        self.startup = facts;
        self
    }

    /// Attaches a staged batch.
    pub fn with_effects(mut self, effects: crate::sdk::SdkEffects) -> Self {
        self.effects = effects;
        self
    }

    /// Attaches a value.
    pub fn with_value(mut self, value: String) -> Self {
        self.value = Some(value);
        self
    }

    /// Attaches a diagnostic detail.
    pub fn with_detail(mut self, detail: String) -> Self {
        self.detail = Some(detail);
        self
    }

    /// Whether this report may be used for `invocation`.
    pub fn matches(&self, invocation: &InvocationId) -> bool {
        self.version == REPORT_VERSION && self.invocation == *invocation
    }
}
