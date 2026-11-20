//! Durable offline operations. Transaction helpers borrow the caller's connection.

use sqlx::{Row, SqliteConnection};

use super::metadata::{get_meta, set_meta};
use super::{CampaignDb, PendingOp};
use crate::error::{DbError, DbResult};

impl CampaignDb {
    pub async fn has_speculative_events(&self) -> DbResult<bool> {
        Ok(get_meta(&self.pool, "local.speculative").await?.as_deref() == Some("1"))
    }

    pub async fn clear_speculative_marker(&self) -> DbResult<()> {
        let mut connection = self.pool.acquire().await?;
        set_meta(&mut connection, "local.speculative", "0").await
    }

    pub async fn mark_pending_projected(&self, id: i64) -> DbResult<()> {
        let mut connection = self.pool.acquire().await?;
        mark_projected(&mut connection, id).await
    }

    /// Client-only association with an active hosted session (ADR-0004).
    pub async fn remote_binding(&self) -> DbResult<Option<String>> {
        Ok(get_meta(&self.pool, "local.remote_session")
            .await?
            .filter(|v| !v.is_empty()))
    }

    pub async fn set_remote_binding(&self, value: Option<&str>) -> DbResult<()> {
        let mut connection = self.pool.acquire().await?;
        set_meta(&mut connection, "local.remote_session", value.unwrap_or("")).await
    }

    pub async fn enqueue_pending_op(
        &self,
        envelope: &dnd_protocol::IntentEnvelope,
        at_ms: i64,
    ) -> DbResult<i64> {
        for existing in self.pending_ops().await? {
            if existing.envelope.intent_id == envelope.intent_id {
                if existing.envelope == *envelope {
                    return Ok(existing.id);
                }
                return Err(DbError::InvalidData {
                    column: "pending_ops.intent",
                    details: "intent id reused with another payload".into(),
                });
            }
        }
        let mut connection = self.pool.acquire().await?;
        insert_pending(&mut connection, envelope, at_ms, false).await
    }

    pub async fn pending_ops(&self) -> DbResult<Vec<PendingOp>> {
        let rows = sqlx::query(
            "SELECT id, intent, status, conflict, projected FROM pending_ops ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                let conflict: Option<String> = row.try_get("conflict")?;
                Ok(PendingOp {
                    id: row.try_get("id")?,
                    envelope: serde_json::from_str(&row.try_get::<String, _>("intent")?)?,
                    status: row.try_get("status")?,
                    projected: row.try_get("projected")?,
                    conflict: conflict.as_deref().map(serde_json::from_str).transpose()?,
                })
            })
            .collect()
    }

    pub async fn mark_pending_conflict(
        &self,
        id: i64,
        reason: &dnd_protocol::RejectReason,
    ) -> DbResult<()> {
        sqlx::query("UPDATE pending_ops SET status = 'conflict', conflict = ? WHERE id = ?")
            .bind(serde_json::to_string(reason)?)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn rebase_pending_op(
        &self,
        id: i64,
        envelope: &dnd_protocol::IntentEnvelope,
        base_version: i64,
    ) -> DbResult<()> {
        sqlx::query("UPDATE pending_ops SET intent = ?, base_version = ?, status = 'pending', conflict = NULL WHERE id = ?")
            .bind(serde_json::to_string(envelope)?).bind(base_version).bind(id).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn delete_pending_op(&self, id: i64) -> DbResult<()> {
        sqlx::query("DELETE FROM pending_ops WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

pub(super) async fn insert_pending(
    conn: &mut SqliteConnection,
    envelope: &dnd_protocol::IntentEnvelope,
    at_ms: i64,
    projected: bool,
) -> DbResult<i64> {
    let result = sqlx::query(
        "INSERT INTO pending_ops (intent, base_version, created_at, projected) VALUES (?, ?, ?, ?)",
    )
    .bind(serde_json::to_string(envelope)?)
    .bind(envelope.expected_version.map(|v| v.0))
    .bind(at_ms)
    .bind(projected)
    .execute(conn)
    .await?;
    Ok(result.last_insert_rowid())
}

pub(super) async fn mark_projected(conn: &mut SqliteConnection, id: i64) -> DbResult<()> {
    sqlx::query("UPDATE pending_ops SET projected = 1 WHERE id = ?")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}
