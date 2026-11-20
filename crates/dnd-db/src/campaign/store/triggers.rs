//! Storage adapter for triggers.

use dnd_protocol::{TriggerDto, TriggerId};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn load_triggers(pool: &SqlitePool) -> DbResult<Vec<TriggerDto>> {
    super::json::load(pool, "SELECT dto FROM triggers ORDER BY id").await
}

pub(in crate::campaign) async fn upsert_trigger(
    conn: &mut SqliteConnection,
    trigger: &TriggerDto,
) -> DbResult<()> {
    super::json::upsert_versioned(
        conn,
        "INSERT INTO triggers (id, dto, version) VALUES (?, ?, ?) \
         ON CONFLICT (id) DO UPDATE SET dto = excluded.dto, version = excluded.version",
        trigger.id,
        trigger,
        trigger.version,
    )
    .await
}

pub(in crate::campaign) async fn trigger_deleted(
    conn: &mut SqliteConnection,
    id: TriggerId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM triggers WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
