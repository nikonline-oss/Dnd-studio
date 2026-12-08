//! Fresh dice entropy for one plugin attempt (ADR-0050, ADR-0079).
//!
//! Every attempt draws a new 256-byte pad from the OS CSPRNG. Nothing is stored, nothing is
//! derived from campaign state, and two attempts never share a pad — unpredictable rolls, not
//! replayable ones.
//!
//! What *is* stable is the attempt's context: the intent id, its payload hash and the source
//! hash. It labels the attempt for the host fence (`dice_entropy_reused` still fires if a caller
//! reuses one attempt number with a different pad), not to reproduce a roll.
//!
//! A retry of an **accepted** intent never reaches this module: the durable receipt answers
//! first. A retry after a **failed** commit draws fresh entropy, which is correct — nothing from
//! the failed attempt was recorded or broadcast.

use sha2::{Digest, Sha256};

const CONTEXT_DOMAIN: &[u8] = b"dndstudio/plugin-dice/v2";
const PAD_LEN: usize = 256;

/// Entropy for one attempt. Deliberately not `Debug`.
pub(crate) struct Fresh {
    attempt: u64,
    pad: [u8; PAD_LEN],
}

impl Fresh {
    pub(crate) fn attempt(&self) -> u64 {
        self.attempt
    }

    pub(crate) fn pad(&self) -> &[u8; PAD_LEN] {
        &self.pad
    }
}

/// Why fresh entropy could not be produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EntropyUnavailable;

/// Builds the bounded, versioned context from the three identity fields.
///
/// Arrival time, source generation and campaign label are excluded: they are not identity.
pub(crate) fn context(intent_id: &str, payload_hash: &[u8; 32], source_sha256: &str) -> Vec<u8> {
    let fields: [&[u8]; 3] = [
        intent_id.as_bytes(),
        payload_hash.as_slice(),
        source_sha256.as_bytes(),
    ];
    let mut out = Vec::with_capacity(
        CONTEXT_DOMAIN.len() + 3 * 8 + intent_id.len() + 32 + source_sha256.len(),
    );
    out.extend_from_slice(CONTEXT_DOMAIN);
    for field in fields {
        out.extend_from_slice(&(field.len() as u64).to_le_bytes());
        out.extend_from_slice(field);
    }
    out
}

/// Draws a new pad, then binds it to `context` to form the attempt number.
///
/// `fill` is injected so tests can prove the two properties that matter: a different pad gives a
/// different attempt, and the pad is used exactly as drawn.
pub(crate) fn fresh<F>(context: &[u8], mut fill: F) -> Result<Fresh, EntropyUnavailable>
where
    F: FnMut(&mut [u8]) -> Result<(), EntropyUnavailable>,
{
    let mut pad = [0u8; PAD_LEN];
    fill(&mut pad)?;

    let mut hasher = Sha256::new();
    hasher.update(context);
    hasher.update(pad);
    let digest = hasher.finalize();
    let mut first = [0u8; 8];
    first.copy_from_slice(&digest[..8]);

    Ok(Fresh {
        attempt: u64::from_le_bytes(first),
        pad,
    })
}

#[cfg(test)]
mod tests;
