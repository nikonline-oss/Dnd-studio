//! Durable journal checkpoints (ADR-0071, EV-2.3).
//!
//! A checkpoint is a base a reader can replay forward from. It is never built from a filtered
//! view, and it is never the source of truth for live play: the projection stays the load path,
//! while a checkpoint is what makes "the journal and the state agree" checkable.

use dnd_game_core::{JournalChain, STATE_FORMAT_VERSION, StateCheckpoint, StateHash, state_hash};
use dnd_protocol::Seq;
use sqlx::Row;

use super::CampaignDb;
use crate::error::{DbError, DbResult};

/// How many checkpoints to keep. The newest is the one a reader uses; older ones are pruned in
/// the same transaction as the insert so the campaign file cannot grow without bound.
pub const DEFAULT_CHECKPOINT_RETENTION: usize = 3;

impl CampaignDb {
    /// Stores one checkpoint and prunes everything older than `retention` newest bases.
    ///
    /// Allowed to delete, never to update: a checkpoint is a statement about the past.
    pub async fn save_state_checkpoint(
        &self,
        checkpoint: &StateCheckpoint,
        created_at: i64,
        retention: usize,
    ) -> DbResult<()> {
        if checkpoint.state_format != STATE_FORMAT_VERSION {
            return Err(DbError::InvalidData {
                column: "state_checkpoint.state_format",
                details: format!(
                    "{} is not the format this build writes ({STATE_FORMAT_VERSION})",
                    checkpoint.state_format
                ),
            });
        }
        let encoded = serde_json::to_string(&checkpoint.state)?;
        let retention = i64::try_from(retention.max(1)).unwrap_or(i64::MAX);
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO state_checkpoint \
             (seq, state_format, state_hash, prefix_hash, state, created_at) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(checkpoint.journal_seq.0)
        .bind(i64::from(checkpoint.state_format))
        .bind(checkpoint.state_hash.to_hex())
        .bind(checkpoint.prefix_hash.to_hex())
        .bind(encoded)
        .bind(created_at)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM state_checkpoint WHERE seq NOT IN \
             (SELECT seq FROM state_checkpoint ORDER BY seq DESC LIMIT ?)",
        )
        .bind(retention)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// The newest checkpoint, if any.
    pub async fn latest_state_checkpoint(&self) -> DbResult<Option<StateCheckpoint>> {
        let row = sqlx::query(
            "SELECT seq, state_format, state_hash, prefix_hash, state FROM state_checkpoint \
             ORDER BY seq DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        row.map(decode).transpose()
    }

    /// The newest checkpoint at or before `seq`, if any.
    pub async fn state_checkpoint_at(&self, seq: Seq) -> DbResult<Option<StateCheckpoint>> {
        let row = sqlx::query(
            "SELECT seq, state_format, state_hash, prefix_hash, state FROM state_checkpoint \
             WHERE seq <= ? ORDER BY seq DESC LIMIT 1",
        )
        .bind(seq.0)
        .fetch_optional(&self.pool)
        .await?;
        row.map(decode).transpose()
    }

    /// Rolling chain head over the events up to and including `seq`.
    ///
    /// A checkpoint's `prefix_hash` describes the journal *at its own sequence*, not the journal as
    /// it stands today, so verification needs the chain at that point. This reads the journal the
    /// user asked to verify rather than every open: the projection stays the load path.
    pub async fn journal_chain_at(&self, seq: Seq) -> DbResult<JournalChain> {
        let rows = sqlx::query("SELECT event FROM event_log WHERE seq <= ? ORDER BY seq")
            .bind(seq.0)
            .fetch_all(&self.pool)
            .await?;
        let mut chain = JournalChain::genesis();
        for row in rows {
            let bytes: String = row.try_get("event")?;
            chain.extend(bytes.as_bytes());
        }
        Ok(chain)
    }

    /// Rolling chain head over every stored event, built from the bytes as they sit in the journal.
    ///
    /// Hashing stored bytes rather than re-encoded events keeps the chain stable across a `serde`
    /// upgrade: an old row keeps the bytes it was written with.
    pub async fn journal_chain(&self) -> DbResult<JournalChain> {
        let rows = sqlx::query("SELECT event FROM event_log ORDER BY seq")
            .fetch_all(&self.pool)
            .await?;
        let mut chain = JournalChain::genesis();
        for row in rows {
            let bytes: String = row.try_get("event")?;
            chain.extend(bytes.as_bytes());
        }
        Ok(chain)
    }
}

fn decode(row: sqlx::sqlite::SqliteRow) -> DbResult<StateCheckpoint> {
    let seq: i64 = row.try_get("seq")?;
    let state_format: i64 = row.try_get("state_format")?;
    let state_format = u32::try_from(state_format).map_err(|_| DbError::InvalidData {
        column: "state_checkpoint.state_format",
        details: state_format.to_string(),
    })?;
    let state_hash =
        StateHash::from_hex(&row.try_get::<String, _>("state_hash")?).ok_or_else(|| {
            DbError::InvalidData {
                column: "state_checkpoint.state_hash",
                details: "not a SHA-256 hex string".to_owned(),
            }
        })?;
    let prefix_hash =
        StateHash::from_hex(&row.try_get::<String, _>("prefix_hash")?).ok_or_else(|| {
            DbError::InvalidData {
                column: "state_checkpoint.prefix_hash",
                details: "not a SHA-256 hex string".to_owned(),
            }
        })?;
    let state: dnd_game_core::GameState = serde_json::from_str(&row.try_get::<String, _>("state")?)
        .map_err(|error| DbError::InvalidData {
            column: "state_checkpoint.state",
            details: error.to_string(),
        })?;
    let checkpoint = StateCheckpoint {
        journal_seq: Seq(seq),
        state_format,
        state_hash,
        prefix_hash,
        state,
    };
    // A stored checkpoint that no longer matches its own hash is corruption, not a base.
    checkpoint
        .verify_state()
        .map_err(|error| DbError::InvalidData {
            column: "state_checkpoint.state",
            details: error.to_string(),
        })?;
    Ok(checkpoint)
}

/// Why a checkpoint was refused during load. Kept separate from [`DbError`] so a caller can tell
/// "the checkpoint is stale" (fall back to the projection) from "the file is broken".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckpointVerdict {
    /// No checkpoint exists (legacy campaign): replay from the projection as before.
    Absent,
    /// The checkpoint matches its own hash and the journal head.
    Verified,
    /// The checkpoint was dropped; live state came from the projection.
    Dropped(&'static str),
}

/// Checks a checkpoint against the journal chain without trusting either side.
pub fn verify_checkpoint(checkpoint: &StateCheckpoint, chain: &JournalChain) -> Result<(), String> {
    if let Err(error) = checkpoint.verify_state() {
        return Err(error.code().to_owned());
    }
    if let Err(error) = checkpoint.verify_prefix(chain) {
        return Err(error.code().to_owned());
    }
    // The recorded base must describe the state it claims, not a newer one.
    if state_hash(&checkpoint.state) != checkpoint.state_hash {
        return Err("state_hash_mismatch".to_owned());
    }
    Ok(())
}
