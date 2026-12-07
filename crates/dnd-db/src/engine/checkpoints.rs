//! Journal checkpoint policy, verification and scheduled writes (EV1.3c).

use dnd_game_core::StateCheckpoint;
use dnd_protocol::Seq;

use crate::error::DbError;

use super::CampaignEngine;

/// When the engine writes a journal checkpoint after a committed batch (ADR-0071).
///
/// Off by default in the library: a checkpoint is a recovery base, and a test or a tool should not
/// pay for one unless it asked. The desktop local server and the session server switch it on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckpointPolicy {
    /// Write a checkpoint when the last committed sequence is a positive multiple of this.
    pub cadence: Option<u64>,
    /// How many checkpoints to keep.
    pub retention: usize,
}

impl CheckpointPolicy {
    /// No checkpoints.
    #[must_use]
    pub const fn disabled() -> Self {
        Self {
            cadence: None,
            retention: crate::campaign::checkpoints::DEFAULT_CHECKPOINT_RETENTION,
        }
    }

    /// A checkpoint every `events` committed events, keeping `retention` of them.
    #[must_use]
    pub const fn every(events: u64, retention: usize) -> Self {
        Self {
            cadence: Some(events),
            retention,
        }
    }

    /// Whether `last_seq` is a checkpoint point.
    #[must_use]
    fn due(self, last_seq: Seq) -> bool {
        match self.cadence {
            Some(cadence) if cadence > 0 => {
                let cadence = i64::try_from(cadence).unwrap_or(i64::MAX);
                last_seq.0 > 0 && last_seq.0 % cadence == 0
            }
            _ => false,
        }
    }
}

impl CampaignEngine {
    /// Enables journal checkpoints for this engine.
    #[must_use]
    pub fn with_checkpoint_policy(mut self, policy: CheckpointPolicy) -> Self {
        self.checkpoints = policy;
        self
    }

    /// Current journal chain head; a checkpoint records it as `prefix_hash`.
    #[must_use]
    pub fn journal_head(&self) -> dnd_game_core::StateHash {
        self.chain.head()
    }

    /// The newest verified checkpoint, or `None` when the campaign predates checkpoints.
    ///
    /// A stored checkpoint that fails its own hash is reported as an error from `latest_..`; this
    /// helper only checks it against the journal head and returns `None` when it does not belong.
    pub async fn verified_checkpoint(&self) -> Result<Option<StateCheckpoint>, DbError> {
        let Some(checkpoint) = self.db.latest_state_checkpoint().await? else {
            return Ok(None);
        };
        if checkpoint.journal_seq > self.last_seq() {
            tracing::warn!(
                code = "future_seq",
                seq = checkpoint.journal_seq.0,
                last = self.last_seq().0,
                "checkpoint is ahead of the journal; ignoring it"
            );
            return Ok(None);
        }
        // The checkpoint describes the journal at its own sequence, not today's head.
        let chain = match self.db.journal_chain_at(checkpoint.journal_seq).await {
            Ok(chain) => chain,
            Err(error) => {
                tracing::warn!(error = %error, "checkpoint rejected: journal unreadable");
                return Ok(None);
            }
        };
        if let Err(code) = crate::campaign::checkpoints::verify_checkpoint(&checkpoint, &chain) {
            tracing::warn!(code = %code, seq = checkpoint.journal_seq.0, "checkpoint rejected");
            return Ok(None);
        }
        Ok(Some(checkpoint))
    }

    /// Writes a journal checkpoint when the policy says so.
    ///
    /// A checkpoint is a recovery base, not data of the campaign: a failing write only drops the
    /// base, never the committed batch, so it is a warning instead of an error. Safe Mode never
    /// writes one — its state has rules removed in memory, and a checkpoint taken now would make
    /// that reduced state authoritative for the next open.
    pub(super) async fn write_checkpoint_if_due(&self, last: Seq, at_ms: i64) {
        if self.safe_mode || !self.checkpoints.due(last) {
            return;
        }
        let checkpoint = StateCheckpoint::capture(&self.state, last, self.chain.clone());
        if let Err(error) = self
            .db
            .save_state_checkpoint(&checkpoint, at_ms, self.checkpoints.retention)
            .await
        {
            tracing::warn!(
                error = %error,
                seq = last.0,
                "journal checkpoint was not written; the batch is still committed"
            );
        }
    }
}
