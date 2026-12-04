//! Wire format between the host and one helper process.
//!
//! Exactly one request frame travels to the helper and exactly one report frame travels back.
//! Both are a `u64` big-endian length followed by JSON, so a reader can refuse an oversized
//! frame before allocating anything and a writer can never emit more than its budget.

use serde::{Deserialize, Serialize};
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
