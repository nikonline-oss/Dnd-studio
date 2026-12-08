//! Stable dice entropy derived from one campaign seed (ADR-0050, EV-1.4b).
//!
//! The seed is fixed once per campaign database. An invocation derives its host fence attempt
//! and 256-byte pad from that seed and a bounded context, so a retry of the same logical intent
//! rolls the same dice across restarts, while a different intent, payload or source stays
//! independent. Nothing here is logged or formatted.

use ring::hmac;

const CONTEXT_DOMAIN: &[u8] = b"dndstudio/plugin-dice/v1";
const PAD_LEN: usize = 256;

/// Derived, secret material for one attempt. Deliberately not `Debug`.
pub(crate) struct Derived {
    attempt: u64,
    pad: [u8; PAD_LEN],
}

impl Derived {
    pub(crate) fn attempt(&self) -> u64 {
        self.attempt
    }

    pub(crate) fn pad(&self) -> &[u8; PAD_LEN] {
        &self.pad
    }
}

/// Builds the bounded, versioned context from the three identity fields.
///
/// The fields are the canonical intent id, the legacy payload hash and the actual source
/// sha256. Arrival time, source generation, pad and campaign label are excluded.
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

/// Derives the attempt fence and the 256-byte pad from the seed and a context.
pub(crate) fn derive(seed: &[u8; 32], context: &[u8]) -> Derived {
    let key = hmac::Key::new(hmac::HMAC_SHA256, seed);
    Derived {
        attempt: attempt_from(&key, context),
        pad: pad_from(&key, context),
    }
}

fn attempt_from(key: &hmac::Key, context: &[u8]) -> u64 {
    let mut message = Vec::with_capacity(7 + context.len());
    message.extend_from_slice(b"attempt");
    message.extend_from_slice(context);
    let tag = hmac::sign(key, &message);
    let mut first = [0u8; 8];
    first.copy_from_slice(&tag.as_ref()[..8]);
    u64::from_le_bytes(first)
}

fn pad_from(key: &hmac::Key, context: &[u8]) -> [u8; PAD_LEN] {
    let mut pad = [0u8; PAD_LEN];
    for block in 0..(PAD_LEN / 32) {
        let mut message = Vec::with_capacity(3 + context.len() + 4);
        message.extend_from_slice(b"pad");
        message.extend_from_slice(context);
        message.extend_from_slice(&(block as u32).to_le_bytes());
        let tag = hmac::sign(key, &message);
        let start = block * 32;
        pad[start..start + 32].copy_from_slice(tag.as_ref());
    }
    pad
}

#[cfg(test)]
mod tests;
