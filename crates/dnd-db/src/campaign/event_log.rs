//! Ordered events and durable intent receipts (including the pre-hash schema).

use dnd_protocol::{IntentId, PayloadHash, Seq};
use sqlx::Row;

use super::{CampaignDb, RecentIntent, StoredEvent};
use crate::codec::uuid_from_str;
use crate::error::{DbError, DbResult};

impl CampaignDb {
    /// Sequence number of the last stored event (0 if none).
    pub async fn last_seq(&self) -> DbResult<Seq> {
        let seq: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(seq), 0) FROM event_log")
            .fetch_one(&self.pool)
            .await?;
        Ok(Seq(seq))
    }

    /// Stored events with `after < seq <= until`, oldest first (ADR-0053). Used to rebuild a
    /// recipient's delta after a reconnect instead of sending a whole snapshot.
    pub async fn events_between(&self, after: Seq, until: Seq) -> DbResult<Vec<StoredEvent>> {
        let rows = sqlx::query(
            "SELECT seq, batch_seq, event FROM event_log WHERE seq > ? AND seq <= ? ORDER BY seq",
        )
        .bind(after.0)
        .bind(until.0)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                let seq = Seq(row.try_get::<i64, _>("seq")?);
                let event: dnd_protocol::Event =
                    serde_json::from_str(&row.try_get::<String, _>("event")?)?;
                Ok(StoredEvent {
                    seq,
                    batch: row.try_get::<Option<i64>, _>("batch_seq")?.map(Seq),
                    event,
                })
            })
            .collect()
    }

    /// Accepted intents for the idempotency window after a restart (ADR-0015): at most `limit`,
    /// recorded at or after `since_ms`, most recent ones, returned oldest first.
    ///
    /// Ordered by arrival time and then `rowid`, not by `last_seq`: an empty batch shares the
    /// sequence number of the event before it, so sequence alone would drop fresh no-ops from
    /// the window in favour of older ones.
    pub async fn recent_intents(&self, limit: usize, since_ms: i64) -> DbResult<Vec<RecentIntent>> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let rows = sqlx::query(
            "SELECT intent_id, last_seq, at_ms, intent_hash FROM intent_receipt \
             WHERE at_ms >= ? ORDER BY at_ms DESC, rowid DESC LIMIT ?",
        )
        .bind(since_ms)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        let mut intents = rows
            .iter()
            .map(|r| {
                Ok(RecentIntent {
                    intent_id: IntentId(uuid_from_str(
                        "event_log.intent_id",
                        &r.try_get::<String, _>("intent_id")?,
                    )?),
                    intent_hash: decode_hash(r.try_get("intent_hash")?)?,
                    last_seq: Seq(r.try_get("last_seq")?),
                    at_ms: r.try_get("at_ms")?,
                })
            })
            .collect::<DbResult<Vec<_>>>()?;
        intents.reverse();
        Ok(intents)
    }

    /// Durable accepted receipt, including operations older than the in-memory cache.
    ///
    /// The receipt table answers first. A fallback to `event_log` keeps campaigns written before
    /// the receipt existed (and any future path that appends events without one) from silently
    /// re-executing an accepted intent; the fallback is a read, never a second writer.
    pub async fn accepted_intent(&self, id: IntentId) -> DbResult<Option<RecentIntent>> {
        let receipt = sqlx::query(
            "SELECT last_seq, intent_hash, at_ms FROM intent_receipt WHERE intent_id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        if let Some(row) = receipt {
            return Ok(Some(RecentIntent {
                intent_id: id,
                intent_hash: decode_hash(row.try_get("intent_hash")?)?,
                last_seq: Seq(row.try_get("last_seq")?),
                at_ms: row.try_get("at_ms")?,
            }));
        }
        let row = sqlx::query("SELECT MAX(seq) AS last_seq, MAX(intent_hash) AS intent_hash, MAX(created_at) AS at_ms FROM event_log WHERE intent_id = ? GROUP BY intent_id")
            .bind(id.to_string()).fetch_optional(&self.pool).await?;
        row.map(|row| {
            let hash: Option<String> = row.try_get("intent_hash")?;
            Ok(RecentIntent {
                intent_id: id,
                intent_hash: decode_hash(hash)?,
                last_seq: Seq(row.try_get("last_seq")?),
                at_ms: row.try_get("at_ms")?,
            })
        })
        .transpose()
    }
}

/// Record the accepted intent on the projection's connection; never commit independently.
///
/// Called for every batch that names an intent, including a batch with no events: that is what
/// makes an accepted no-op durable and a retry after a restart return the original outcome.
pub(super) async fn insert_receipt(
    conn: &mut sqlx::SqliteConnection,
    intent_id: IntentId,
    intent_hash: Option<PayloadHash>,
    last_seq: Seq,
    at_ms: i64,
) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO intent_receipt (intent_id, intent_hash, last_seq, at_ms) VALUES (?, ?, ?, ?)",
    )
    .bind(intent_id.to_string())
    .bind(intent_hash.map(|hash| hash.to_hex()))
    .bind(last_seq.0)
    .bind(at_ms)
    .execute(conn)
    .await?;
    Ok(())
}

/// Append on the projection's connection; never commit independently.
pub(super) async fn append(
    conn: &mut sqlx::SqliteConnection,
    record: &super::BatchRecord,
    seq: Seq,
    event: &dnd_protocol::Event,
) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO event_log \
                     (seq, intent_id, intent_hash, actor_user_id, event, created_at, batch_seq) \
                     VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(seq.0)
    .bind(record.batch.caused_by.map(|i| i.to_string()))
    .bind(record.intent_hash.map(|h| h.to_hex()))
    .bind(record.actor.map(|u| u.to_string()))
    .bind(serde_json::to_string(event)?)
    .bind(record.at_ms)
    .bind(record.batch.seq.0)
    .execute(conn)
    .await?;
    Ok(())
}

fn decode_hash(value: Option<String>) -> DbResult<Option<PayloadHash>> {
    value
        .map(|value| {
            PayloadHash::from_hex(&value).ok_or(DbError::InvalidData {
                column: "event_log.intent_hash",
                details: value,
            })
        })
        .transpose()
}
