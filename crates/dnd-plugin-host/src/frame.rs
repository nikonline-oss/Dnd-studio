//! Wire format between the host and one helper process.
//!
//! Exactly one request frame travels to the helper and exactly one report frame travels back.
//! Both are a `u64` big-endian length followed by JSON, so a reader can refuse an oversized
//! frame before allocating anything and a writer can never emit more than its budget.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::fencing::InvocationId;

/// Hard ceiling for a request frame in the helper, above any accepted policy budget.
pub const MAX_REQUEST_BYTES: usize = 16 * 1024 * 1024;

/// Bytes reserved for the length prefix.
pub const LENGTH_PREFIX_BYTES: usize = 8;

/// Frame transport failures.
#[derive(Debug, Error)]
pub enum FrameError {
    /// The declared or actual frame length exceeds the budget.
    #[error("the frame exceeds its budget ({0} bytes)")]
    TooLarge(usize),
    /// The peer stopped before a whole frame arrived.
    #[error("the frame is truncated")]
    Truncated,
    /// The underlying pipe failed.
    #[error("the frame could not be transferred: {0}")]
    Io(String),
}

/// One invocation, as the helper receives it.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RequestFrame {
    /// Request format version.
    pub version: u8,
    /// Profile id the helper must recognise.
    pub profile: String,
    /// Identity and content hashes the report must echo.
    pub invocation: InvocationId,
    /// Budgets enforced inside the helper.
    pub budget: GuestBudget,
    /// Guest source. Passed through stdin, never through argv or the environment.
    pub source: String,
    /// Immutable input for this invocation.
    pub input: String,
    /// Read-only snapshot the prelude exposes as `ctx.view` and `ctx.store`.
    pub snapshot: SdkSnapshot,
    /// Entropy for `ctx.dice.roll`, as lowercase hex (ADR-0074).
    ///
    /// Derived by the caller from a host secret and the invocation identity, never fresh
    /// randomness per attempt: a guest that throws away an unfavourable roll must not get a new
    /// one on the retry. Absent means `ctx.dice.roll` refuses with `rng_unavailable`.
    pub dice_pad: Option<String>,
}

/// What of the world the guest may read: one immutable frame, nothing live.
///
/// `view` is expected to be produced by the caller's audience filter (ADR-0049). This crate does
/// not filter it and cannot prove noninterference; it only guarantees the guest gets exactly this
/// snapshot and cannot reach anything else.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SdkSnapshot {
    /// JSON object text, exposed as a frozen `ctx.view`.
    pub view: String,
    /// Committed rows of the guest's own store namespace.
    pub store: BTreeMap<String, Value>,
}

/// The subset of the policy the helper enforces itself.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GuestBudget {
    /// Guest wall deadline, enforced by the interrupt handler.
    pub guest_wall_ms: u64,
    /// VM allocation limit.
    pub vm_bytes: u64,
    /// Guest stack limit.
    pub stack_bytes: u64,
    /// Largest value the helper may report.
    pub result_bytes: usize,
    /// Maximum cumulative mutating SDK calls.
    pub effect_count: usize,
    /// Maximum cumulative JSON bytes of staged effect objects.
    pub effect_bytes: usize,
    /// Cache hint entries this invocation may keep in memory.
    pub cache_entries: usize,
    /// Cache hint lifetime, in milliseconds, counted from one instant per invocation.
    pub cache_ttl_ms: u64,
}

/// Writes one bounded length-prefixed frame.
pub fn write_frame(
    writer: &mut impl std::io::Write,
    bytes: &[u8],
    max_bytes: usize,
) -> Result<(), FrameError> {
    if bytes.len() > max_bytes {
        return Err(FrameError::TooLarge(bytes.len()));
    }
    let length = u64::try_from(bytes.len()).map_err(|_| FrameError::TooLarge(bytes.len()))?;
    writer
        .write_all(&length.to_be_bytes())
        .map_err(|error| FrameError::Io(error.to_string()))?;
    writer
        .write_all(bytes)
        .map_err(|error| FrameError::Io(error.to_string()))?;
    writer
        .flush()
        .map_err(|error| FrameError::Io(error.to_string()))
}

/// Reads one bounded length-prefixed frame.
pub fn read_frame(
    reader: &mut impl std::io::Read,
    max_bytes: usize,
) -> Result<Vec<u8>, FrameError> {
    let mut prefix = [0_u8; LENGTH_PREFIX_BYTES];
    match reader.read_exact(&mut prefix) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
            return Err(FrameError::Truncated);
        }
        Err(error) => return Err(FrameError::Io(error.to_string())),
    }
    let length = u64::from_be_bytes(prefix);
    let length = usize::try_from(length).map_err(|_| FrameError::TooLarge(usize::MAX))?;
    if length > max_bytes {
        return Err(FrameError::TooLarge(length));
    }
    let mut bytes = vec![0_u8; length];
    reader
        .read_exact(&mut bytes)
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::UnexpectedEof => FrameError::Truncated,
            _ => FrameError::Io(error.to_string()),
        })?;
    Ok(bytes)
}
