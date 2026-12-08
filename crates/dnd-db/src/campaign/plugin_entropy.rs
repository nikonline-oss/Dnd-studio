//! Private durable entropy for plugin dice rolls.
//!
//! The campaign file keeps one seed in `campaign_meta` under `plugin.dice.seed.v1`, encoded as
//! exactly 64 lowercase hex characters. It never enters the event log, projections, snapshots or
//! checkpoints: callers read it through this module only. The API stores a caller-supplied
//! candidate; it never generates entropy itself.

use super::CampaignDb;
use super::metadata::get_meta;
use crate::error::{DbError, DbResult};

/// Key holding the 32-byte seed as exactly 64 lowercase hex characters.
const META_PLUGIN_ENTROPY_SEED: &str = "plugin.dice.seed.v1";

/// Constant details: an error must not echo the stored value, which is secret material.
const INVALID_SEED: &str = "expected 64 lowercase hex characters";

/// Constant error text: a driver or trigger message may contain the seed, so it is never surfaced.
const STORAGE_UNAVAILABLE: &str = "plugin entropy storage unavailable";

impl CampaignDb {
    /// The stored plugin entropy seed, if a caller has initialized one.
    pub async fn plugin_entropy_seed(&self) -> DbResult<Option<[u8; 32]>> {
        let value = get_meta(&self.pool, META_PLUGIN_ENTROPY_SEED)
            .await
            .map_err(|_| storage_unavailable())?;
        match value {
            Some(value) => decode_seed(&value).map(Some),
            None => Ok(None),
        }
    }

    /// Store `candidate` unless a seed already exists, and return the stored seed.
    ///
    /// The first caller wins: an existing seed is read back, never replaced or rotated. Callers
    /// supply fresh CSPRNG bytes; this API does not generate entropy.
    pub async fn init_plugin_entropy_seed(&self, candidate: [u8; 32]) -> DbResult<[u8; 32]> {
        let mut tx = self.pool.begin().await.map_err(|_| storage_unavailable())?;
        // The first statement decides the winner; a deferred read-then-write would let two
        // transactions race and one fail on a snapshot upgrade.
        sqlx::query(
            "INSERT INTO campaign_meta (key, value) VALUES (?, ?) ON CONFLICT (key) DO NOTHING",
        )
        .bind(META_PLUGIN_ENTROPY_SEED)
        .bind(encode_seed(&candidate))
        .execute(&mut *tx)
        .await
        .map_err(|_| storage_unavailable())?;
        // Read the winner on the same connection so the row reflects this transaction's view.
        let value = get_meta(&mut *tx, META_PLUGIN_ENTROPY_SEED)
            .await
            .map_err(|_| storage_unavailable())?
            .ok_or_else(missing_seed)?;
        let seed = decode_seed(&value)?;
        tx.commit().await.map_err(|_| storage_unavailable())?;
        Ok(seed)
    }
}

fn encode_seed(seed: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &byte in seed {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    out
}

fn decode_seed(value: &str) -> DbResult<[u8; 32]> {
    if value.len() != 64 {
        return Err(invalid_seed());
    }
    let bytes = value.as_bytes();
    let mut seed = [0u8; 32];
    for (i, slot) in seed.iter_mut().enumerate() {
        let hi = hex_digit(bytes[2 * i]).ok_or_else(invalid_seed)?;
        let lo = hex_digit(bytes[2 * i + 1]).ok_or_else(invalid_seed)?;
        *slot = (hi << 4) | lo;
    }
    Ok(seed)
}

/// Only lowercase hex is accepted: uppercase would give one seed two encodings.
fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn invalid_seed() -> DbError {
    DbError::InvalidData {
        column: "campaign_meta.value",
        details: INVALID_SEED.into(),
    }
}

fn missing_seed() -> DbError {
    DbError::InvalidData {
        column: "campaign_meta.value",
        details: "plugin entropy seed row is missing after initialization".into(),
    }
}

fn storage_unavailable() -> DbError {
    DbError::Io(std::io::Error::other(STORAGE_UNAVAILABLE))
}
