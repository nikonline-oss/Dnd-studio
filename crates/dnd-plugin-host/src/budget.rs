//! Budgets of one host invocation.
//!
//! A budget is mandatory: [`HostPolicy`] keeps every field optional so that a missing limit is
//! visible, and [`HostPolicy::resolve`] refuses to build a policy with a missing, zero or
//! inconsistent value. [`HostPolicy::v0`] is a candidate profile for internal fixtures, not a
//! service-level guarantee and not a release default.

use serde::{Deserialize, Serialize};

use crate::error::HostError;

/// Candidate profile id reported by the host and echoed in diagnostics.
pub const HOST_POLICY_VERSION: &str = "host-v0";

/// Smallest gap between the guest wall and the supervision deadline, in milliseconds.
pub const MIN_DEADLINE_MARGIN_MS: u64 = 100;

/// Budgets as configured by the caller. Any `None` field is a refusal, not a default.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HostPolicy {
    /// Guest wall deadline enforced inside the helper by the interrupt handler.
    pub guest_wall_ms: Option<u64>,
    /// Independent supervision deadline enforced by the host process.
    pub parent_deadline_ms: Option<u64>,
    /// VM allocation limit inside the helper.
    pub vm_bytes: Option<u64>,
    /// Guest stack limit inside the helper.
    pub stack_bytes: Option<u64>,
    /// Largest request frame, which carries the source and the input.
    pub input_bytes: Option<usize>,
    /// Largest result frame and, independently, the largest capped stdout.
    pub result_bytes: Option<usize>,
    /// Maximum cumulative mutating SDK calls per invocation.
    pub effect_count: Option<usize>,
    /// Maximum cumulative JSON bytes of staged effect objects.
    pub effect_bytes: Option<usize>,
    /// Largest retained stderr.
    pub stderr_bytes: Option<usize>,
    /// `ctx.cache` hint entries one invocation may keep in memory.
    pub cache_entries: Option<usize>,
    /// `ctx.cache` hint lifetime in milliseconds. Derived data: losing it never changes an outcome.
    pub cache_ttl_ms: Option<u64>,
    /// Concurrent invocations for one campaign.
    pub per_campaign_slots: Option<usize>,
    /// Concurrent invocations for the whole host.
    pub global_slots: Option<usize>,
    /// Helper failures tolerated inside [`HostPolicy::window_ms`].
    pub restarts_per_window: Option<u32>,
    /// Window used by the restart budget.
    pub window_ms: Option<u64>,
    /// Pause after the restart budget is exhausted.
    pub cooldown_ms: Option<u64>,
}

impl HostPolicy {
    /// Candidate values for internal fixtures. Research numbers, not a production SLA.
    pub const fn v0() -> Self {
        Self {
            guest_wall_ms: Some(500),
            parent_deadline_ms: Some(2_000),
            vm_bytes: Some(32 * 1024 * 1024),
            stack_bytes: Some(512 * 1024),
            input_bytes: Some(1024 * 1024),
            result_bytes: Some(256 * 1024),
            stderr_bytes: Some(64 * 1024),
            effect_count: Some(4096),
            effect_bytes: Some(1024 * 1024),
            cache_entries: Some(64),
            cache_ttl_ms: Some(30_000),
            per_campaign_slots: Some(8),
            global_slots: Some(32),
            restarts_per_window: Some(3),
            window_ms: Some(60_000),
            cooldown_ms: Some(1_000),
        }
    }

    /// Validates every budget and returns the values the host will enforce.
    pub fn resolve(self) -> Result<ResolvedPolicy, HostError> {
        let guest_wall_ms = required(self.guest_wall_ms, "guest wall")?;
        let parent_deadline_ms = required(self.parent_deadline_ms, "supervision deadline")?;
        // Not merely greater: the supervision deadline starts when the process is spawned, while
        // the guest wall starts after the VM exists. A narrow gap would report `deadline` for an
        // ordinary interrupted loop instead of the guest's own `interrupt`.
        let margin = parent_deadline_ms.saturating_sub(guest_wall_ms);
        if margin < MIN_DEADLINE_MARGIN_MS {
            return Err(HostError::InvalidPolicy(format!(
                "the supervision deadline must exceed the guest wall by at least                  {MIN_DEADLINE_MARGIN_MS} ms"
            )));
        }
        let per_campaign_slots = required_usize(self.per_campaign_slots, "per-campaign slots")?;
        let global_slots = required_usize(self.global_slots, "global slots")?;
        if global_slots < per_campaign_slots {
            return Err(HostError::InvalidPolicy(
                "global slots cannot be fewer than per-campaign slots".to_owned(),
            ));
        }
        Ok(ResolvedPolicy {
            guest_wall_ms,
            parent_deadline_ms,
            vm_bytes: required(self.vm_bytes, "vm bytes")?,
            stack_bytes: required(self.stack_bytes, "stack bytes")?,
            input_bytes: required_usize(self.input_bytes, "input bytes")?,
            result_bytes: required_usize(self.result_bytes, "result bytes")?,
            stderr_bytes: required_usize(self.stderr_bytes, "stderr bytes")?,
            effect_count: required_usize(self.effect_count, "effect count")?,
            effect_bytes: required_usize(self.effect_bytes, "effect bytes")?,
            cache_entries: required_usize(self.cache_entries, "cache entries")?,
            cache_ttl_ms: required(self.cache_ttl_ms, "cache ttl")?,
            per_campaign_slots,
            global_slots,
            restarts_per_window: match self.restarts_per_window {
                Some(value) if value > 0 => value,
                _ => {
                    return Err(HostError::InvalidPolicy(
                        "restarts per window must be a positive number".to_owned(),
                    ));
                }
            },
            window_ms: required(self.window_ms, "restart window")?,
            cooldown_ms: required(self.cooldown_ms, "cooldown")?,
        })
    }
}

impl Default for HostPolicy {
    fn default() -> Self {
        Self::v0()
    }
}

/// Budgets the host enforces after validation. Every field is non-zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResolvedPolicy {
    /// Guest wall deadline enforced inside the helper.
    pub guest_wall_ms: u64,
    /// Independent supervision deadline enforced by the host.
    pub parent_deadline_ms: u64,
    /// VM allocation limit inside the helper.
    pub vm_bytes: u64,
    /// Guest stack limit inside the helper.
    pub stack_bytes: u64,
    /// Largest request frame.
    pub input_bytes: usize,
    /// Largest result frame and capped stdout.
    pub result_bytes: usize,
    /// Maximum cumulative mutating SDK calls.
    pub effect_count: usize,
    /// Maximum cumulative JSON bytes of staged effect objects.
    pub effect_bytes: usize,
    /// Largest retained stderr.
    pub stderr_bytes: usize,
    /// `ctx.cache` hint entries one invocation may keep in memory.
    pub cache_entries: usize,
    /// `ctx.cache` hint lifetime in milliseconds.
    pub cache_ttl_ms: u64,
    /// Concurrent invocations for one campaign.
    pub per_campaign_slots: usize,
    /// Concurrent invocations for the whole host.
    pub global_slots: usize,
    /// Helper failures tolerated inside the window.
    pub restarts_per_window: u32,
    /// Window used by the restart budget, in milliseconds.
    pub window_ms: u64,
    /// Pause after the restart budget is exhausted, in milliseconds.
    pub cooldown_ms: u64,
}

impl ResolvedPolicy {
    /// Profile id reported in diagnostics.
    pub fn version(&self) -> &'static str {
        HOST_POLICY_VERSION
    }
}

fn required(value: Option<u64>, what: &str) -> Result<u64, HostError> {
    match value {
        Some(value) if value > 0 => Ok(value),
        Some(_) => Err(HostError::InvalidPolicy(format!("{what} must be positive"))),
        None => Err(HostError::InvalidPolicy(format!("{what} is missing"))),
    }
}

fn required_usize(value: Option<usize>, what: &str) -> Result<usize, HostError> {
    match value {
        Some(value) if value > 0 => Ok(value),
        Some(_) => Err(HostError::InvalidPolicy(format!("{what} must be positive"))),
        None => Err(HostError::InvalidPolicy(format!("{what} is missing"))),
    }
}
