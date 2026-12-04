//! JSON sizing and buffering with a byte ceiling checked before each write.
//!
//! This bounds encoded bytes, not allocator overhead or process RSS. Counting uses a sink;
//! encoding completes in memory before a caller publishes any bytes to a pipe.

use std::io::{self, Write};

use serde::Serialize;
use thiserror::Error;

/// A byte refusal is distinct from a serialization failure.
#[derive(Debug, Error)]
pub enum EncodeError {
    /// The JSON representation would exceed the supplied ceiling.
    #[error("JSON exceeds its byte budget")]
    TooLarge,
    /// Serialization failed for a reason other than the ceiling.
    #[error("JSON serialization failed: {0}")]
    Json(serde_json::Error),
}

/// Counts JSON bytes without materializing the representation.
pub fn json_len(value: &impl Serialize, limit: usize) -> Result<usize, EncodeError> {
    Ok(serialize(value, io::sink(), limit)?.written)
}

/// Encodes all JSON bytes, or refuses without exposing a partial representation.
pub fn encode_json(value: &impl Serialize, limit: usize) -> Result<Vec<u8>, EncodeError> {
    Ok(serialize(value, Vec::new(), limit)?.inner)
}

fn serialize<W: Write>(
    value: &impl Serialize,
    inner: W,
    limit: usize,
) -> Result<LimitedWriter<W>, EncodeError> {
    let mut writer = LimitedWriter {
        inner,
        limit,
        written: 0,
        exceeded: false,
    };
    match serde_json::to_writer(&mut writer, value) {
        Ok(()) => Ok(writer),
        Err(_) if writer.exceeded => Err(EncodeError::TooLarge),
        Err(error) => Err(EncodeError::Json(error)),
    }
}

struct LimitedWriter<W> {
    inner: W,
    limit: usize,
    written: usize,
    exceeded: bool,
}

impl<W: Write> Write for LimitedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.limit.saturating_sub(self.written) {
            self.exceeded = true;
            return Err(io::Error::other("JSON byte budget exceeded"));
        }
        let count = self.inner.write(bytes)?;
        self.written += count;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
