//! Prelude SDK v0: what a guest may call, and what the host accepts back (ADR-0067, EV-1.2).
//!
//! The SDK is one-frame: the guest receives an immutable `view` snapshot, reads committed
//! `store` rows of its own namespace and stages effects in memory. Nothing is committed here.
//! The helper validates every operation as it happens, and the host validates the reported batch
//! again with the same functions, so a bug in either side cannot turn a refusal into a write.
//!
//! Two properties this module makes mechanical rather than promised:
//!
//! - **All or nothing.** The first refused SDK operation poisons the invocation: the state keeps
//!   the first stable code, every later operation is refused, and [`SdkState::effects`] returns
//!   an empty batch. A guest that catches the JavaScript error cannot rescue the batch.
//! - **A record is not an event.** [`JournalRecord`] carries the namespace the host stamped from
//!   the invocation, the guest's local label and an opaque payload. There is no field a guest can
//!   use to claim a sequence number, an actor or a core event type; turning a record into an
//!   authoritative event belongs to the commit slice (EV-1.3).
//!
//! Deliberately absent from v0: randomness and dice (`rng_unavailable` until EV-1.4), system
//! rules such as HP/AC/`applyDamage` (a system plugin facade over this SDK, ADR-0005), audience
//! filtering (the caller supplies an already-filtered `view`; this crate cannot prove
//! noninterference) and any commit path.

pub mod dice;
mod effects;
mod limits;
mod state;
mod validation;

pub use effects::{
    CacheWrite, DiceDraw, JournalRecord, MAX_JOURNAL_PAYLOAD_BYTES, MAX_JOURNAL_TYPE_BYTES,
    SdkEffects, SdkReject, StoreChange,
};
pub use state::SdkState;
pub use validation::{journal_problem, validate_effects, validate_effects_budget};

/// Version of the SDK surface described in `sdk/prelude.d.ts`.
pub const SDK_VERSION: u32 = 1;

#[cfg(test)]
mod tests;
