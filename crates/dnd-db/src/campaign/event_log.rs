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
    pub async fn recent_intents(&self, limit: usize, since_ms: i64) -> DbResult<Vec<RecentIntent>> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let rows = sqlx::query(
            "SELECT intent_id, MAX(seq) AS last_seq, MAX(created_at) AS at_ms, \
             MAX(intent_hash) AS intent_hash FROM event_log \
             WHERE intent_id IS NOT NULL AND created_at >= ? GROUP BY intent_id \
             ORDER BY last_seq DESC LIMIT ?",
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
    pub async fn accepted_intent(&self, id: IntentId) -> DbResult<Option<RecentIntent>> {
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
