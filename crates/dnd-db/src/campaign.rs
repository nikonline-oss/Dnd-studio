//! Campaign storage façade. Implementations live in responsibility-specific modules.

use dnd_protocol::{EventBatch, IntentId, PayloadHash, Role, Seq, UserId};
use sqlx::SqlitePool;
use std::path::PathBuf;

pub mod checkpoints;
mod event_log;
mod history;
mod lifecycle;
mod load;
mod metadata;
mod pending;
mod plugin_entropy;
mod projection;
pub mod rebuild;
mod store;

/// The user that owns the campaign on this machine (the GM in local play).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalUser {
    pub id: UserId,
    pub name: String,
    pub role: Role,
}

/// One event read back from `event_log` (ADR-0053): its own sequence number and the first
/// sequence number of the batch it was committed in, when the campaign recorded one.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredEvent {
    pub seq: Seq,
    pub batch: Option<Seq>,
    pub event: dnd_protocol::Event,
}

/// One accepted batch of events, as written to `event_log`.
#[derive(Clone, Debug, PartialEq)]
pub struct BatchRecord {
    pub batch: EventBatch,
    /// Hash of the intent payload (`IntentEnvelope::payload_hash`), if the batch has an intent.
    pub intent_hash: Option<PayloadHash>,
    pub actor: Option<UserId>,
    pub at_ms: i64,
}

/// An accepted intent as recorded in `event_log`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentIntent {
    pub intent_id: IntentId,
    /// `None` for rows written before payload hashes were stored (migration 0004).
    pub intent_hash: Option<PayloadHash>,
    /// Sequence number of the last event of its batch.
    pub last_seq: Seq,
    /// When it was recorded (unix ms).
    pub at_ms: i64,
}

/// A durable offline edit awaiting the authoritative session server (ADR-0004).
#[derive(Clone, Debug, PartialEq)]
pub struct PendingOp {
    pub id: i64,
    pub envelope: dnd_protocol::IntentEnvelope,
    pub status: String,
    pub conflict: Option<dnd_protocol::RejectReason>,
    pub projected: bool,
}

/// What happened while opening a campaign.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenReport {
    /// Backup taken because migrations were pending.
    pub pre_migration_backup: Option<PathBuf>,
}

/// An open campaign file.
#[derive(Debug, Clone)]
pub struct CampaignDb {
    pool: SqlitePool,
    path: PathBuf,
}
